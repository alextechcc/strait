//! The runner cell: the Rust a notebook runs its program with (a struct `App` and a
//! `#[runner] impl App { pub fn run(&mut self, …) }`, crate graph-ui), written for the
//! program's expansion (the module `notebook` of the runner's crate).
//!
//! A program gets a **plain** cell (no kind: the notebook gives every input at each run and
//! nothing is kept), and may fit a **kind** that keeps state from one run to the next:
//!
//! - [`Kind::Steps`]: an exported struct with kept fields (`next`, book: State) is made at the
//!   first run; at each later one it moves to its next instant (`step`: each kept field
//!   becomes what `next` said) and is given its other inputs (`targets/runners/steps.rs`).
//! - [`Kind::Messages`]: an exported struct in the set the prelude's `run` takes as its
//!   `update` (`{ was: _, message: _, now: _ }`) is given one message a run; its `now` is kept
//!   as the next `was`, the model (`targets/runners/messages.rs`).
//! - [`Kind::Page`], [`Kind::Sources`]: named, not built here yet.
//!
//! Which kinds fit is read from compiler facts ([`facts`]): the kept fields the compiler
//! found, and whether a struct is in the prelude's `run.update`. Never from how a name is
//! spelt. Each cell is written to match a hand-written target in
//! `tests/targets/runners/` (the tests in `tests/targets.rs`).
//!
//! The editors of the notebook's inputs are here too ([`editor`]): a `graph_ui::Ui` made from
//! the compiler's description of an input's set (`InputShape`), and a Rust type whose JSON
//! form is the one that editor writes ([`rust_type`]).

use graph_compiler::book::include::Files;
use graph_compiler::book::view::InputShape as S;
use graph_ui::{Json, Ui};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use std::collections::HashMap;

// ---------------------------------------------------------------- what the expansion runs

/// A struct Rust runs, as the expansion writes it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Runs {
    /// The exported name (`thermostat`), which is also its module's.
    pub name: String,
    /// Its Rust types: the struct, its inputs, its outputs.
    pub ty: String,
    pub inputs_ty: String,
    pub outputs_ty: String,
    /// Each input: its field, and its Rust type as written.
    pub inputs: Vec<(String, String)>,
    /// Each output: its field, and its Rust type as written.
    pub outputs: Vec<(String, String)>,
    /// Whether `new` and `update` answer with a `Result` (the struct has conditions to test).
    pub refuses: bool,
    /// Whether working its outputs out may stop at a failure (it is settled: `outputs()`).
    pub traps: bool,
    /// The steps it keeps in cells (`impl_graph!(…, cells [sensor, smooth])`).
    pub cells: Vec<String>,
    /// The types of the expansion that are `Copy`, by name, as far as this struct's inputs
    /// and outputs name them.
    pub copy: Vec<String>,
}

impl Runs {
    /// Whether a type of this struct's inputs or outputs is `Copy`.
    pub fn is_copy(&self, ty: &str) -> bool {
        const PRIMITIVE: &[&str] = &[
            "bool", "char", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32", "f64",
        ];
        PRIMITIVE.contains(&ty) || self.copy.iter().any(|c| c == ty)
    }
}

/// A type written as text, as the page shows it (`graph_std::VecList<u16>`).
fn type_text(ty: &syn::Type) -> String {
    quote!(#ty).to_string().replace(" :: ", "::").replace(":: ", "::").replace(" < ", "<").replace(" >", ">").replace("< ", "<")
}

/// The structs Rust runs in an expansion: each `impl_graph!(G, GInputs, GOutputs, …)`, in the
/// module named for the export.
pub fn runs_of(file: &syn::File) -> Vec<Runs> {
    fn fields_of(items: &[syn::Item], name: &str) -> Vec<(String, String)> {
        for it in items {
            if let syn::Item::Struct(s) = it {
                if s.ident == name {
                    return s.fields.iter().filter_map(|f| Some((f.ident.as_ref()?.to_string(), type_text(&f.ty)))).collect();
                }
            }
        }
        Vec::new()
    }
    fn copy_types(items: &[syn::Item], out: &mut Vec<String>) {
        for it in items {
            let (attrs, name) = match it {
                syn::Item::Struct(s) => (&s.attrs, s.ident.to_string()),
                syn::Item::Enum(e) => (&e.attrs, e.ident.to_string()),
                syn::Item::Mod(m) => {
                    if let Some((_, inner)) = &m.content {
                        copy_types(inner, out);
                    }
                    continue;
                }
                _ => continue,
            };
            let derives = quote!(#(#attrs)*).to_string();
            if derives.contains("derive") && derives.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "Copy") {
                out.push(name);
            }
        }
    }
    let mut copy = Vec::new();
    copy_types(&file.items, &mut copy);
    let mut out = Vec::new();
    let mut walk = |name: String, items: &[syn::Item]| {
        for inner in items {
            let syn::Item::Macro(mac) = inner else { continue };
            if mac.mac.path.segments.last().map(|s| s.ident.to_string()).as_deref() != Some("impl_graph") {
                continue;
            }
            // the arguments, split at the commas outside brackets: `G, GInputs, GOutputs,
            // InputError, ok|result` and then `settle Trap, ok|result` or `cells [a, b]`
            let mut args: Vec<Vec<proc_macro2::TokenTree>> = vec![Vec::new()];
            for t in mac.mac.tokens.clone() {
                match &t {
                    proc_macro2::TokenTree::Punct(p) if p.as_char() == ',' => args.push(Vec::new()),
                    _ => args.last_mut().expect("one at least").push(t),
                }
            }
            let text = |a: &[proc_macro2::TokenTree]| a.iter().map(|t| t.to_string()).collect::<String>();
            if args.len() < 5 {
                continue;
            }
            let ty = text(&args[0]);
            let traps = args.iter().skip(5).any(|a| a.first().is_some_and(|t| t.to_string() == "settle"));
            let mut cells = Vec::new();
            for a in args.iter().skip(5) {
                if let [proc_macro2::TokenTree::Ident(k), proc_macro2::TokenTree::Group(g)] = a.as_slice() {
                    if k == "cells" {
                        cells.extend(g.stream().into_iter().filter(|t| matches!(t, proc_macro2::TokenTree::Ident(_))).map(|t| t.to_string()));
                    }
                }
            }
            out.push(Runs {
                name: name.trim_start_matches("r#").to_string(),
                inputs_ty: text(&args[1]),
                outputs_ty: text(&args[2]),
                inputs: fields_of(items, &text(&args[1])),
                outputs: fields_of(items, &text(&args[2])),
                refuses: text(&args[4]) == "result",
                traps,
                cells,
                ty,
                copy: copy.clone(),
            });
        }
    };
    for it in &file.items {
        let syn::Item::Mod(m) = it else { continue };
        let Some((_, items)) = &m.content else { continue };
        walk(m.ident.to_string(), items);
    }
    out
}

/// The types of an expansion that derive `graph_ui::Interface`.
pub fn interfaces_of(file: &syn::File) -> Vec<String> {
    fn walk(items: &[syn::Item], out: &mut Vec<String>) {
        for it in items {
            let (attrs, name) = match it {
                syn::Item::Struct(s) => (&s.attrs, s.ident.to_string()),
                syn::Item::Enum(e) => (&e.attrs, e.ident.to_string()),
                syn::Item::Mod(m) => {
                    if let Some((_, inner)) = &m.content {
                        walk(inner, out);
                    }
                    continue;
                }
                _ => continue,
            };
            if quote!(#(#attrs)*).to_string().contains("graph_ui :: Interface") {
                out.push(name);
            }
        }
    }
    let mut out = Vec::new();
    walk(&file.items, &mut out);
    out
}

/// An input of the program the cell takes although no struct Rust runs takes it: its name
/// and its Rust type.
#[derive(Clone, Debug, PartialEq)]
pub struct Extra {
    pub name: String,
    pub ty: String,
}

// ---------------------------------------------------------------- kinds

/// A kind of runner: what is kept from one run to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Structs with kept fields, made once and stepped.
    Steps,
    /// A struct in the prelude's `run.update`, given one message a run, keeping its model.
    Messages,
    /// A page of the HTML library that keeps state (run by the notebook, `live.rs`).
    Page,
    /// Values a struct gets from outside as the program runs (`get`, book: Rust).
    Sources,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Page, Kind::Messages, Kind::Steps, Kind::Sources];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Steps => "Steps",
            Kind::Messages => "Messages",
            Kind::Page => "Page",
            Kind::Sources => "Sources",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name().eq_ignore_ascii_case(s))
    }
}

/// What the compiler says about the structs Rust runs that decides the kinds that fit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// Each struct's kept fields (a field its `next` names), by struct.
    pub kept: Vec<(String, Vec<String>)>,
    /// The structs in the set the prelude's `run` takes as its `update`.
    pub updates: Vec<String>,
}

impl Facts {
    pub fn kept_of(&self, run: &str) -> &[String] {
        self.kept.iter().find(|(n, _)| n == run).map(|(_, k)| k.as_slice()).unwrap_or(&[])
    }
}

/// The facts of a program (with its `export` lines) about the structs Rust runs: the kept
/// fields from the lowering, and membership in `run.update` asked of the evaluator.
pub fn facts(program: &str, files: Files, runs: &[Runs]) -> Facts {
    let mut out = Facts::default();
    // each struct's name in the program, by its Rust type (its module may be named apart
    // from it: `step_` beside an included file's `step`)
    let mut names: Vec<(String, String)> = runs.iter().map(|r| (r.name.clone(), r.name.clone())).collect();
    if let Ok(c) = graph_compiler::Source::text(program).files(files).lower() {
        for info in &c.items.runners {
            let Some(r) = runs.iter().find(|r| r.ty == info.rust_name) else { continue };
            if let Some(n) = names.iter_mut().find(|(m, _)| *m == r.name) {
                n.1 = info.name.clone();
            }
            let kept: Vec<String> = info.inputs.iter().filter(|(p, _, kept)| *kept && p.len() == 1).map(|(p, _, _)| p[0].clone()).collect();
            // by the struct's module (`sensor`, as the cell names it) and by the program's
            // name for it (`Sensor`)
            if !kept.is_empty() {
                if info.name != r.name {
                    out.kept.push((info.name.clone(), kept.clone()));
                }
                out.kept.push((r.name.clone(), kept));
            }
        }
    }
    if runs.is_empty() {
        return out;
    }
    let mut probe = program.to_string();
    for (k, (_, name)) in names.iter().enumerate() {
        probe.push_str(&format!("\n__runner_update_{k}: {name} is run.update;"));
    }
    if let Ok(p) = graph_compiler::Source::text(&probe).files(files).evaluate() {
        for (k, (module, _)) in names.iter().enumerate() {
            if p.show(&format!("__runner_update_{k}")).is_ok_and(|t| t == "true") {
                out.updates.push(module.clone());
            }
        }
    }
    out
}

/// Whether a kind fits, and why not when it does not.
#[derive(Clone, Debug, PartialEq)]
pub enum Fit {
    Fits,
    No(String),
}

/// The struct a Messages runner gives its messages to: in `run.update`, with an input `was`
/// and an output `now` of one Rust type.
fn messages_run<'a>(runs: &'a [Runs], facts: &Facts) -> Result<&'a Runs, String> {
    let mut why = "no exported struct is in the set the prelude's `run` takes as its `update` (`{ was: _, message: _, now: _ }`)".to_string();
    for r in runs.iter().filter(|r| facts.updates.contains(&r.name)) {
        let was = r.inputs.iter().find(|(f, _)| f == "was");
        let now = r.outputs.iter().find(|(f, _)| f == "now");
        match (was, now) {
            (Some((_, a)), Some((_, b))) if a == b => return Ok(r),
            (Some((_, a)), Some((_, b))) => why = format!("`{}`'s `now` is a `{b}` in Rust and its `was` a `{a}`: the model cannot be kept", r.name),
            _ => why = format!("`{}` gives no `now` to keep (it is known when compiling)", r.name),
        }
    }
    Err(why)
}

/// The structs a Steps runner steps: those with kept fields (each given its other inputs
/// with `update` at each step).
fn steps_runs<'a>(runs: &'a [Runs], facts: &Facts) -> Result<Vec<&'a Runs>, String> {
    let kept: Vec<&Runs> = runs.iter().filter(|r| !facts.kept_of(&r.name).is_empty()).collect();
    if kept.is_empty() {
        return Err("no exported struct has kept fields (a `next` that names its inputs)".into());
    }
    Ok(kept)
}

/// Each kind, in the order the automatic choice tries them (Page, Messages, Steps, Sources),
/// with whether it fits.
pub fn kinds(runs: &[Runs], facts: &Facts) -> Vec<(Kind, Fit)> {
    Kind::ALL
        .into_iter()
        .map(|k| {
            let fit = match k {
                Kind::Page => Fit::No("a page that keeps state is run by the notebook itself; its Rust form is not built yet".into()),
                Kind::Sources => Fit::No("not built yet".into()),
                Kind::Messages => messages_run(runs, facts).map(|_| Fit::Fits).unwrap_or_else(Fit::No),
                Kind::Steps => steps_runs(runs, facts).map(|_| Fit::Fits).unwrap_or_else(Fit::No),
            };
            (k, fit)
        })
        .collect()
}

/// The kind chosen when none is picked: the first that fits; `None`, the plain cell.
pub fn auto(kinds: &[(Kind, Fit)]) -> Option<Kind> {
    kinds.iter().find(|(_, f)| *f == Fit::Fits).map(|(k, _)| *k)
}

// ---------------------------------------------------------------- the cell

fn ty(t: &str) -> TokenStream {
    syn::parse_str::<syn::Type>(t).map(|t| quote!(#t)).unwrap_or_else(|_| quote!(graph_ui::Written))
}

fn ident(name: &str) -> syn::Ident {
    syn::parse_str::<syn::Ident>(name).unwrap_or_else(|_| format_ident!("r#{}", name))
}

fn docs(lines: &[String]) -> TokenStream {
    let lines = lines.iter().map(|l| format!(" {l}"));
    quote!(#(#[doc = #lines])*)
}

/// The runner cell: `None` the plain cell, else one of `kind` (which must fit: else the
/// reason). `run` takes one parameter for each input of the structs Rust runs (an input two
/// of them share by name and type is one parameter; one whose name another uses for another
/// type is named for its struct), then `extras`, whose types `decls` declares.
pub fn cell(kind: Option<Kind>, runs: &[Runs], facts: &Facts, extras: &[Extra], decls: &str) -> Result<String, String> {
    // the parameters, and each struct's name for each of its inputs
    let mut params: Vec<(String, String)> = Vec::new();
    let mut given: Vec<Vec<String>> = Vec::new();
    for r in runs {
        let mut names = Vec::new();
        for (f, t) in &r.inputs {
            let name = match params.iter().find(|(n, _)| n == f) {
                Some((_, t2)) if t2 == t => f.clone(),
                Some(_) => format!("{}_{f}", r.name),
                None => f.clone(),
            };
            if !params.iter().any(|(n, _)| *n == name) {
                params.push((name.clone(), t.clone()));
            }
            names.push(name);
        }
        given.push(names);
    }
    let own = params.len();
    for e in extras {
        if !params.iter().any(|(n, _)| *n == e.name) {
            params.push((e.name.clone(), e.ty.clone()));
        }
    }
    let passed: Vec<syn::Ident> = params[own..].iter().map(|(n, _)| ident(n)).collect();

    // the structs kept, by kind
    let stepped: Vec<&Runs> = match kind {
        Some(Kind::Steps) => steps_runs(runs, facts)?,
        _ => Vec::new(),
    };
    let model: Option<&Runs> = match kind {
        Some(Kind::Messages) => Some(messages_run(runs, facts)?),
        _ => None,
    };
    if let Some(k @ (Kind::Page | Kind::Sources)) = kind {
        return Err(format!("the {} runner is not built yet", k.name()));
    }

    // how often each parameter is used, so that only a use before the last clones (a
    // struct uses each of its inputs once: in `update`, or in `new` at the first run)
    let mut uses: HashMap<&str, usize> = HashMap::new();
    for names in &given {
        for n in names {
            *uses.entry(n.as_str()).or_default() += 1;
        }
    }
    let mut used: HashMap<String, usize> = HashMap::new();
    let mut take = |r: &Runs, name: &str, t: &str| -> TokenStream {
        let k = used.entry(name.to_string()).or_default();
        *k += 1;
        let id = ident(name);
        if *k < uses.get(name).copied().unwrap_or(0) && !r.is_copy(t) {
            quote!(#id.clone())
        } else {
            quote!(#id)
        }
    };

    // the runner's own fields beside the structs: the model, what the last run worked out
    let reported: Vec<&Runs> = runs.iter().filter(|r| !r.cells.is_empty()).collect();
    let own_fields: Vec<&str> = match (model.is_some(), !reported.is_empty()) {
        (true, true) => vec!["model", "ran"],
        (true, false) => vec!["model"],
        (false, true) => vec!["ran"],
        (false, false) => vec![],
    };
    // each struct is kept in a field of its name (unless the runner's own has it)
    let field_of = |r: &Runs| -> syn::Ident {
        if own_fields.contains(&r.name.as_str()) {
            format_ident!("{}_struct", r.name)
        } else {
            ident(&r.name)
        }
    };

    let mut body = Vec::new();
    // the extra inputs are only named: one alone, or a tuple of them
    match passed.as_slice() {
        [] => {}
        [one] => body.push(quote!(let _ = &#one;)),
        many => body.push(quote!(let _ = (#(&#many),*);)),
    }
    let mut ran_items = Vec::new();
    for (r, names) in runs.iter().zip(&given) {
        let var = ident(&r.name);
        let field = field_of(r);
        let (g, gi) = (ident(&r.ty), ident(&r.inputs_ty));
        let label = format!("{}: {{e}}", r.name);
        let refused = if r.refuses { quote!(.map_err(|e| format!(#label))?) } else { quote!() };
        let stepped_here = stepped.iter().any(|s| s.name == r.name);
        let kept = if stepped_here { facts.kept_of(&r.name) } else { &[] };
        let is_model = model.is_some_and(|m| m.name == r.name);
        // the Messages struct is given the model as its `was`
        if is_model {
            let n = &names[r.inputs.iter().position(|(f, _)| f == "was").expect("messages_run found it")];
            let was_ty = &r.inputs.iter().find(|(f, _)| f == "was").expect("found").1;
            let w = ident(n);
            let start = if r.is_copy(was_ty) { quote!(self.model.unwrap_or(#w)) } else { quote!(self.model.clone().unwrap_or(#w)) };
            body.push(quote!(let #w = #start;));
        }
        // each input once: in `new` (every one) or in `update` (those not kept)
        let mut fields = Vec::new();
        let mut sets = Vec::new();
        for ((f, t), n) in r.inputs.iter().zip(names) {
            let fi = ident(f);
            let v = take(r, n, t);
            fields.push(if f == n && v.to_string() == fi.to_string() { quote!(#fi) } else { quote!(#fi: #v) });
            if !kept.contains(f) {
                sets.push(quote!(i.#fi = #v));
            }
        }
        let update = match sets.as_slice() {
            [] => None,
            [one] => Some(quote!(update(|i| #one)#refused;)),
            many => Some(quote!(update(|i| { #(#many;)* })#refused;)),
        };
        let some_arm = match (stepped_here, r.refuses, update) {
            // refused, the step is not taken either: it is taken on a copy
            (true, true, Some(u)) => quote! {
                let mut next = g.clone();
                next.step();
                next.#u
                *g = next;
                g
            },
            (true, _, u) => {
                let u = u.map(|u| quote!(g.#u));
                quote! {
                    g.step();
                    #u
                    g
                }
            }
            (false, _, Some(u)) => quote! {
                g.#u
                g
            },
            (false, _, None) => quote!(g),
        };
        body.push(quote! {
            let #var = match &mut self.#field {
                Some(g) => {
                    #some_arm
                }
                None => self.#field.insert(#g::new(#gi { #(#fields),* })#refused),
            };
        });
        // its outputs, through the getters
        if r.traps {
            body.push(quote!(let #var = #var.outputs().map_err(|e| format!(#label))?;));
        } else if r.cells.is_empty() {
            body.push(quote!(let #var = #var.to_outputs();));
        } else {
            let ran = format_ident!("{}_ran", r.name.trim_start_matches("r#"));
            body.push(quote!(let (#var, #ran) = graph_runtime::worked_out(#var, |g| g.to_outputs());));
            let name = &r.name;
            ran_items.push(quote!((#name, #ran)));
        }
        if is_model {
            let was_ty = &r.inputs.iter().find(|(f, _)| f == "was").expect("found").1;
            body.push(if r.is_copy(was_ty) { quote!(self.model = Some(#var.now);) } else { quote!(self.model = Some(#var.now.clone());) });
        }
    }
    if !ran_items.is_empty() {
        body.push(quote!(self.ran = vec![#(#ran_items),*];));
    }
    let outs: Vec<syn::Ident> = runs.iter().map(|r| ident(&r.name)).collect();
    let out_fields: Vec<TokenStream> = runs
        .iter()
        .map(|r| {
            let (n, t) = (ident(&r.name), ty(&r.outputs_ty));
            quote!(pub #n: #t)
        })
        .collect();

    let graph_use = if runs.iter().any(|r| r.traps) { quote!(use graph_runtime::Graph;) } else { quote!() };
    let uses_items = if runs.is_empty() {
        quote!(use graph_ui::{runner, Interface};)
    } else {
        quote! {
            #graph_use
            use graph_ui::{runner, Interface};
            use notebook::*;
        }
    };
    let decls: Vec<syn::Item> = syn::parse_file(decls).map(|f| f.items).unwrap_or_default();

    // the runner: what it keeps
    let (each, last) = match kind {
        Some(Kind::Steps) => ("step", "step"),
        Some(Kind::Messages) => ("message", "message"),
        _ => ("run", "run"),
    };
    let mut kept_doc = format!("What is kept from one {each} to the next: ");
    if model.is_some() {
        kept_doc.push_str("the model, once a message has come, and ");
    }
    kept_doc.push_str("each exported struct, once made");
    if !reported.is_empty() {
        kept_doc.push_str(&format!(", and what the last {last} worked out"));
    }
    kept_doc.push('.');
    let app_doc = docs(&wrap(&kept_doc));
    let skip = if model.is_some() { quote!(#[interface(skip)]) } else { quote!() };
    let mut app_fields: Vec<TokenStream> = Vec::new();
    if let Some(m) = model {
        let t = ty(&m.inputs.iter().find(|(f, _)| f == "was").map(|(_, t)| t.as_str()).unwrap_or("()"));
        app_fields.push(quote!(model: Option<#t>));
    }
    for r in runs {
        let (f, t) = (field_of(r), ty(&r.ty));
        app_fields.push(quote!(#skip #f: Option<#t>));
    }
    if !reported.is_empty() {
        app_fields.push(quote!(#skip ran: graph_ui::Ran));
    }
    let derive = if model.is_some() { quote!(#[derive(Default, Interface)]) } else { quote!(#[derive(Default)]) };
    let app = if app_fields.is_empty() {
        let doc = docs(&["The runner keeps nothing: each run is worked out from its inputs alone.".into()]);
        quote! {
            #doc
            #[derive(Default)]
            pub struct App;
        }
    } else {
        quote! {
            #app_doc
            #derive
            pub struct App {
                #(#app_fields),*
            }
        }
    };
    let attr = if model.is_some() { quote!(#[runner(state)]) } else { quote!(#[runner]) };
    let ran_fn = if reported.is_empty() {
        quote!()
    } else {
        let doc = docs(&[format!("What the last {last} worked out: the cells it filled, by struct.")]);
        quote! {
            #doc
            pub fn ran(&self) -> &graph_ui::Ran {
                &self.ran
            }
        }
    };
    let out_doc = docs(&[format!("What a {each} gives: each exported struct's outputs.")]);
    let mut run_doc = vec!["Each parameter is an input the notebook gives.".to_string()];
    match (kind, model) {
        (Some(Kind::Steps), _) => {
            let mut kept: Vec<String> = Vec::new();
            for (r, names) in runs.iter().zip(&given) {
                if !stepped.iter().any(|s| s.name == r.name) {
                    continue;
                }
                let k = facts.kept_of(&r.name);
                for ((f, _), n) in r.inputs.iter().zip(names) {
                    if k.contains(f) && !kept.contains(&format!("`{n}`")) {
                        kept.push(format!("`{n}`"));
                    }
                }
            }
            run_doc[0].push_str(&format!(" A kept one ({}) is", kept.join(", ")));
            run_doc.push("where it starts: it is read at the first step only.".into());
        }
        (Some(Kind::Messages), Some(m)) => {
            let names = &given[runs.iter().position(|r| r.name == m.name).expect("one of them")];
            let n = &names[m.inputs.iter().position(|(f, _)| f == "was").expect("found")];
            run_doc[0].push_str(&format!(" `{n}` is the model before the first"));
            run_doc.push("message: it is read then only.".into());
        }
        _ => {}
    }
    if runs.is_empty() {
        run_doc.push("No struct of the program has a Rust form to run yet (write `export name;` in a".into());
        run_doc.push("cell to see why). The inputs are given to the program's names all the same.".into());
    }
    let run_doc = docs(&run_doc);
    let ps: Vec<TokenStream> = params
        .iter()
        .map(|(n, t)| {
            let (n, t) = (ident(n), ty(t));
            quote!(#n: #t)
        })
        .collect();
    let file = quote! {
        #uses_items
        #(#decls)*
        #app
        #out_doc
        #[derive(Interface)]
        pub struct Out {
            #(#out_fields),*
        }
        #attr
        impl App {
            #run_doc
            pub fn run(&mut self, #(#ps),*) -> Result<Out, String> {
                #(#body)*
                Ok(Out { #(#outs),* })
            }
            #ran_fn
        }
    };
    let file = syn::parse2::<syn::File>(file).map_err(|e| format!("the runner cell is not Rust: {e}"))?;
    Ok(prettyplease::unparse(&file))
}

/// A doc's text in lines of at most 88 characters, as the targets lay it out.
fn wrap(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for w in text.split(' ') {
        match lines.last_mut() {
            Some(l) if l.len() + 1 + w.len() <= 88 => {
                l.push(' ');
                l.push_str(w);
            }
            _ => lines.push(w.to_string()),
        }
    }
    lines
}

/// A cell as the generator lays it out (`prettyplease`), for comparing one written by hand
/// with one generated: comments that are not docs are left out.
pub fn laid_out(rust: &str) -> Result<String, String> {
    syn::parse_file(rust).map(|f| prettyplease::unparse(&f)).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- the editors

/// What a choice of values (`InputShape::Values`) is to an editor.
pub enum Vals {
    /// Whole numbers, each once, `min ..= max` with none left out: a number in bounds.
    Range(i128, i128),
    /// Whole numbers.
    Ints,
    /// Texts: each as the text itself (the page shows it quoted).
    Strs(Vec<String>),
    /// Anything else (tags, a mix): each by how the language writes it.
    Labels,
}

/// The text a text literal of the language writes (`"a\"b"` is `a"b`).
pub fn text_of(literal: &str) -> Option<String> {
    use graph_syntax::book::ExprKind;
    match graph_syntax::book::parse_expr_str(literal).ok()?.kind {
        ExprKind::Text(t) => Some(t),
        _ => None,
    }
}

pub fn vals(values: &[String]) -> Vals {
    let ints: Option<Vec<i128>> = values.iter().map(|v| v.parse().ok()).collect();
    if let Some(ints) = ints.filter(|i| !i.is_empty()) {
        let (min, max) = (*ints.iter().min().unwrap(), *ints.iter().max().unwrap());
        let mut sorted = ints.clone();
        sorted.sort();
        sorted.dedup();
        return if sorted.len() == ints.len() && max - min + 1 == ints.len() as i128 { Vals::Range(min, max) } else { Vals::Ints };
    }
    let strs: Option<Vec<String>> = values.iter().map(|v| text_of(v)).collect();
    match strs.filter(|s| !s.is_empty()) {
        Some(s) => Vals::Strs(s),
        None => Vals::Labels,
    }
}

/// The names the alternatives of a choice of structs are picked by: each struct's name, or
/// `alternative k`; a name used twice gets its place too. The enum [`rust_type`] declares
/// names its variants the same.
pub fn choice_labels(alts: &[S]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (k, a) in alts.iter().enumerate() {
        let name = match a {
            S::Struct { name: Some(n), .. } => n.clone(),
            _ => format!("alternative {}", k + 1),
        };
        out.push(if out.contains(&name) { format!("{name} ({})", k + 1) } else { name });
    }
    out
}

/// An alternative that is one value is all said by its name: nothing more to give.
pub fn one_value(s: &S) -> Option<&String> {
    match s {
        S::Values(v) if v.len() == 1 => v.first(),
        _ => None,
    }
}

/// What an input's editor says beyond its shape, by the path of a part of the input
/// (`""` the input itself, `qty` a field, `[]` a list's members, `items[].qty`): a set the
/// widget cannot show all of (`checked`, the set as the language writes it), a set that
/// depends on other inputs (`from`, their paths), a value another decides (`decided`, how the
/// program writes it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    pub checked: HashMap<String, String>,
    pub from: HashMap<String, Vec<String>>,
    pub decided: HashMap<String, String>,
}

/// The path of a field of the part at `at`.
pub fn field_path(at: &str, f: &str) -> String {
    if at.is_empty() {
        f.to_string()
    } else {
        format!("{at}.{f}")
    }
}

/// The path of the members of the list at `at`.
pub fn member_path(at: &str) -> String {
    format!("{at}[]")
}

/// The editor of an input, as a graph-ui schema.
pub fn editor(s: &S) -> Ui {
    editor_with(s, &Marks::default())
}

/// The editor of an input, with what its set says beyond its shape.
pub fn editor_with(s: &S, marks: &Marks) -> Ui {
    editor_at(s, marks, "")
}

fn editor_at(s: &S, marks: &Marks, at: &str) -> Ui {
    let ui = shape_at(s, marks, at);
    let ui = match marks.from.get(at) {
        Some(from) => Ui::From { of: Box::new(ui), from: from.clone() },
        None => ui,
    };
    let ui = match marks.checked.get(at) {
        Some(set) => Ui::Checked { of: Box::new(ui), set: set.clone() },
        None => ui,
    };
    match marks.decided.get(at) {
        Some(by) => Ui::Decided { of: Box::new(ui), by: by.clone() },
        None => ui,
    }
}

fn shape_at(s: &S, marks: &Marks, at: &str) -> Ui {
    match s {
        S::Text { set, .. } => Ui::Expr { set: set.clone() },
        S::Bool => Ui::Bool,
        S::Str { set, .. } => Ui::Str {
            // a set that is one regex and nothing more is the pattern
            pattern: set.strip_prefix("r\"").and_then(|r| r.strip_suffix('"')).filter(|r| !r.contains('"')).map(str::to_string),
        },
        S::Number { set, float: Some(_), .. } => Ui::Float { ty: set.clone() },
        S::Number { set, whole: true, min, max, .. } => Ui::Int { ty: set.clone(), min: min.clone(), max: max.clone() },
        S::Number { set, .. } => Ui::Ratio { ty: set.clone() },
        S::Values(values) => match vals(values) {
            Vals::Range(min, max) => Ui::int("", min, max),
            Vals::Ints => Ui::OneOf {
                of: Box::new(Ui::Int { ty: String::new(), min: None, max: None }),
                values: values.iter().map(|v| Json::Num(v.clone())).collect(),
            },
            Vals::Strs(texts) => Ui::OneOf { of: Box::new(Ui::Str { pattern: None }), values: texts.into_iter().map(Json::Str).collect() },
            Vals::Labels => Ui::Enum { name: String::new(), variants: values.iter().map(|v| (v.clone(), Ui::Unit)).collect() },
        },
        S::Either(alts) => Ui::Enum {
            name: String::new(),
            variants: alts
                .iter()
                .map(|(label, a)| (label.clone(), if one_value(a).is_some() { Ui::Unit } else { editor_at(a, marks, &field_path(at, label)) }))
                .collect(),
        },
        S::Optional(x) => Ui::Option(Box::new(editor_at(x, marks, at))),
        S::List { member, max } => Ui::List { item: Box::new(editor_at(member, marks, &member_path(at))), min: None, max: max.map(|m| m as u64) },
        S::Tuple(items) => Ui::Tuple(items.iter().enumerate().map(|(k, x)| editor_at(x, marks, &format!("{at}[{k}]"))).collect()),
        S::Struct { name, fields } => Ui::Struct {
            name: name.clone().unwrap_or_default(),
            fields: fields.iter().map(|(f, x)| (f.clone(), editor_at(x, marks, &field_path(at, f)))).collect(),
        },
        S::Choice { alts, .. } => {
            let labels = choice_labels(alts);
            Ui::Enum {
                name: String::new(),
                variants: labels.iter().cloned().zip(alts.iter().zip(&labels).map(|(a, l)| editor_at(a, marks, &field_path(at, l)))).collect(),
            }
        }
        S::Map { key, value } => Ui::Map { key: Box::new(editor_at(key, marks, &format!("{at}{{key}}"))), value: Box::new(editor_at(value, marks, &format!("{at}{{}}"))) },
        S::SetData { member } => Ui::Set { item: Box::new(editor_at(member, marks, &member_path(at))) },
    }
}

/// The set an editor lets through, as the language writes it: what the widget alone keeps a
/// value in (a number in its bounds, a text matching its pattern, one of its values, a list
/// of at most so many). `None` when the widget is a value typed in the language (it lets
/// anything through, and the language checks it). Comparing this with the input's set
/// (`(widget) is (set)`) tells whether the widget shows all of the set.
pub fn widget_set(ui: &Ui) -> Option<String> {
    let bounded = |base: &str, min: &Option<String>, max: &Option<String>| {
        let mut t = base.to_string();
        if let Some(m) = min {
            t.push_str(&format!(": >= {m}"));
        }
        if let Some(m) = max {
            t.push_str(&format!(": <= {m}"));
        }
        t
    };
    Some(match ui {
        Ui::Unit => "()".into(),
        Ui::Bool => "Bool".into(),
        Ui::Int { min, max, .. } => format!("({})", bounded("Int", min, max)),
        Ui::Float { ty } => if ty.starts_with("Float32") { "Float32" } else { "Float64" }.into(),
        Ui::Ratio { .. } => "Rational".into(),
        Ui::Char => return None,
        Ui::Str { pattern: Some(p) } => format!("r\"{p}\""),
        Ui::Str { pattern: None } => "Str".into(),
        Ui::Option(x) => format!("({}) | None", widget_set(x)?),
        Ui::List { item, max, .. } => match max {
            Some(m) => format!("[{}; <= {m}]", widget_set(item)?),
            None => format!("[{}; _]", widget_set(item)?),
        },
        Ui::Tuple(items) => format!("[{}]", items.iter().map(widget_set).collect::<Option<Vec<_>>>()?.join(", ")),
        Ui::Struct { fields, .. } => {
            let fs: Option<Vec<String>> = fields.iter().map(|(f, u)| Some(format!("{f}: {}", widget_set(u)?))).collect();
            format!("{{ {} }}", fs?.join(", "))
        }
        Ui::OneOf { values, .. } => {
            let vs: Option<Vec<String>> = values
                .iter()
                .map(|v| match v {
                    Json::Str(t) => Some(format!("{t:?}")),
                    Json::Num(n) => Some(n.clone()),
                    _ => None,
                })
                .collect();
            vs?.join(" | ")
        }
        Ui::Enum { variants, .. } if variants.iter().all(|(_, u)| *u == Ui::Unit) => variants.iter().map(|(l, _)| l.clone()).collect::<Vec<_>>().join(" | "),
        Ui::From { of, .. } | Ui::Decided { of, .. } => widget_set(of)?,
        Ui::Checked { set, .. } => set.clone(),
        _ => return None,
    })
}

/// A Rust type for an input of the program, so that a runner cell can have it as a
/// parameter: `(type, whether it has a Default)`. Its JSON form (graph-ui) is the form
/// [`editor`] writes, so the value the page holds is given both to the runner and to the
/// program. Enums and structs it needs are added to `decls`, named after `hint`. A set with
/// no such type is `graph_ui::Written`: the value as text in the language.
pub fn rust_type(s: &S, hint: &str, decls: &mut Vec<(String, String)>) -> (String, bool) {
    const WRITTEN: &str = "graph_ui::Written";
    let ident = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !t.starts_with(|c: char| c.is_ascii_digit());
    let field = |f: &str| match f {
        "type" | "match" | "struct" | "enum" | "fn" | "impl" | "mod" | "use" | "let" | "loop" | "move" | "ref" | "trait" | "where" | "while" | "for" | "in" | "if" | "else" | "const" | "static" | "pub" | "as" | "dyn" | "async" | "await" | "break" | "continue" | "return" | "true" | "false" | "unsafe" | "extern" | "box" | "do" | "try" | "yield" | "macro" | "final" | "override" | "priv" | "typeof" | "unsized" | "virtual" | "become" | "abstract" => format!("r#{f}"),
        _ => f.to_string(),
    };
    let camel = |t: &str| -> String {
        let mut out = String::new();
        for part in t.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()) {
            let mut cs = part.chars();
            out.extend(cs.next().map(|c| c.to_ascii_uppercase()));
            out.push_str(cs.as_str());
        }
        if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
            out.insert(0, 'T');
        }
        out
    };
    // a declaration under a name no other one has (the same one twice is one)
    fn declare(decls: &mut Vec<(String, String)>, want: String, body: impl Fn(&str) -> String) -> String {
        let mut name = want.clone();
        let mut k = 1;
        loop {
            let text = body(&name);
            match decls.iter().find(|(n, _)| *n == name) {
                Some((_, t)) if *t == text => return name,
                Some(_) => {
                    k += 1;
                    name = format!("{want}{k}");
                }
                None => {
                    decls.push((name.clone(), text));
                    return name;
                }
            }
        }
    }
    match s {
        S::Bool => ("bool".into(), true),
        S::Str { .. } => ("String".into(), true),
        S::Number { float: Some(k), .. } => (if *k == "Float32" { "f32" } else { "f64" }.into(), true),
        S::Number { whole: true, min, max, .. } => {
            let fits = |x: &Option<String>| x.as_ref().is_none_or(|x| x.parse::<i64>().is_ok());
            (if fits(min) && fits(max) && (min.is_some() || max.is_some()) { "i64" } else { "i128" }.into(), true)
        }
        S::Values(values) => match vals(values) {
            Vals::Range(..) | Vals::Ints => ("i64".into(), true),
            Vals::Strs(_) => ("String".into(), true),
            Vals::Labels if values.iter().all(|v| ident(v)) && values.len() > 1 => {
                let name = declare(decls, camel(hint), |n| {
                    let vs: Vec<String> = values.iter().enumerate().map(|(k, v)| format!("    {}{v},\n", if k == 0 { "#[default]\n    " } else { "" })).collect();
                    format!("#[derive(Interface, Clone, Debug, Default, PartialEq)]\npub enum {n} {{\n{}}}\n", vs.concat())
                });
                (name, true)
            }
            // (a mix of values: each is picked by how the language writes it)
            Vals::Labels => ("String".into(), true),
        },
        S::Optional(x) => (format!("Option<{}>", rust_type(x, hint, decls).0), true),
        S::List { member, .. } | S::SetData { member } => (format!("Vec<{}>", rust_type(member, hint, decls).0), true),
        S::Map { key, value } => (
            format!("Vec<({}, {})>", rust_type(key, &format!("{hint}_key"), decls).0, rust_type(value, &format!("{hint}_value"), decls).0),
            true,
        ),
        S::Tuple(items) if (1..=8).contains(&items.len()) => {
            let mut all_default = true;
            let parts: Vec<String> = items
                .iter()
                .enumerate()
                .map(|(k, x)| {
                    let (t, d) = rust_type(x, &format!("{hint}_{}", k + 1), decls);
                    all_default &= d;
                    format!("{t},")
                })
                .collect();
            (format!("({})", parts.join(" ")), all_default)
        }
        S::Struct { name, fields } if fields.iter().all(|(f, _)| ident(f)) => {
            let mut all_default = true;
            let parts: Vec<String> = fields
                .iter()
                .map(|(f, x)| {
                    let (t, d) = rust_type(x, &format!("{hint}_{f}"), decls);
                    all_default &= d;
                    format!("    pub {}: {t},\n", field(f))
                })
                .collect();
            let derive = if all_default { "Interface, Clone, Debug, Default" } else { "Interface, Clone, Debug" };
            let want = name.clone().filter(|n| ident(n)).map(|n| camel(&n)).unwrap_or_else(|| camel(hint));
            let name = declare(decls, want, |n| format!("#[derive({derive})]\npub struct {n} {{\n{}}}\n", parts.concat()));
            (name, all_default)
        }
        S::Choice { alts, .. }
            if choice_labels(alts).iter().all(|l| ident(l)) && alts.iter().all(|a| matches!(a, S::Struct { fields, .. } if fields.iter().all(|(f, _)| ident(f)))) =>
        {
            let labels = choice_labels(alts);
            let variants: Vec<String> = alts
                .iter()
                .zip(&labels)
                .map(|(a, l)| {
                    let S::Struct { fields, .. } = a else { return String::new() };
                    let fs: Vec<String> = fields.iter().map(|(f, x)| format!("{}: {}", field(f), rust_type(x, &format!("{hint}_{l}_{f}"), decls).0)).collect();
                    format!("    {l} {{ {} }},\n", fs.join(", "))
                })
                .collect();
            let name = declare(decls, camel(hint), |n| format!("#[derive(Interface, Clone, Debug)]\npub enum {n} {{\n{}}}\n", variants.concat()));
            (name, false)
        }
        _ => (WRITTEN.into(), true),
    }
}

/// A value of an editor's schema where it starts (as the page starts it): the least whole
/// number in bounds, the first of a few values, an empty list, each field's start.
pub fn start_of(ui: &Ui) -> Json {
    match ui {
        Ui::Unit | Ui::Option(_) | Ui::Ref(_) => Json::Null,
        Ui::Bool => Json::Bool(false),
        Ui::Int { min, max, .. } => {
            let lo = min.as_ref().and_then(|m| m.parse::<i128>().ok());
            let hi = max.as_ref().and_then(|m| m.parse::<i128>().ok());
            let mut b = 0i128;
            if let Some(l) = lo {
                b = b.max(l);
            }
            if let Some(h) = hi {
                b = b.min(h);
            }
            Json::Num(b.to_string())
        }
        Ui::Float { .. } => Json::Num("0".into()),
        Ui::Ratio { .. } => Json::Str("0".into()),
        Ui::Char => Json::Str("a".into()),
        Ui::Str { .. } | Ui::Expr { .. } => Json::Str(String::new()),
        Ui::List { item, min, .. } => Json::Arr((0..min.unwrap_or(0).min(64)).map(|_| start_of(item)).collect()),
        Ui::Set { .. } | Ui::Map { .. } => Json::Arr(Vec::new()),
        Ui::Tuple(items) => Json::Arr(items.iter().map(start_of).collect()),
        Ui::Struct { fields, .. } => Json::Obj(fields.iter().map(|(f, u)| (f.clone(), start_of(u))).collect()),
        Ui::Enum { variants, .. } => match variants.first() {
            Some((n, Ui::Unit)) => Json::Str(n.clone()),
            Some((n, u)) => Json::Obj(vec![(n.clone(), start_of(u))]),
            None => Json::Null,
        },
        Ui::OneOf { values, .. } => values.first().cloned().unwrap_or(Json::Null),
        Ui::Checked { of, .. } | Ui::From { of, .. } | Ui::Decided { of, .. } => start_of(of),
    }
}
