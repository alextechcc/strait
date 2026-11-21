//! The compiler as a library: Rust tokens in, a description of the finished graphs out.
//! The macro, the lint command and tests are front doors to `compile`.

pub mod book;
pub mod cx;
pub mod eval;
pub mod facts;
pub mod format;
pub mod graph;
pub mod ident;
pub mod prelude;
pub mod reflect;
pub mod structs;
pub mod text;
pub mod types;
pub mod value;

pub use cx::*;
pub use value::*;

use graph_syntax::{Item, Unit};
use proc_macro2::{Span, TokenStream};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;

trait IntoTs {
    fn into_token_stream2(self) -> TokenStream;
}
impl IntoTs for proc_macro2::Ident {
    fn into_token_stream2(self) -> TokenStream {
        TokenStream::from(proc_macro2::TokenTree::Ident(self))
    }
}

pub struct Output {
    pub name: String,
    pub term: TermId,
    pub desc: Rc<Desc>,
}

pub struct GraphExport {
    pub rust_name: String,
    pub ports: Vec<Port>,
    pub outputs: Vec<Output>,
    /// Door tests for value ports whose Rust type has members outside the port's type:
    /// (port index, template whose body is the test).
    pub doors: Vec<(usize, usize)>,
    /// For a source port: tests for the keys and for the values the host provides.
    pub source_doors: Vec<(usize, Option<usize>, Option<usize>)>,
    pub span: Span,
}

pub enum Export {
    Const { rust_name: String, value: Value, span: Span },
    Graph(GraphExport),
}

pub struct Compiled {
    pub cx: Cx,
    pub exports: Vec<Export>,
    pub unit_env: Env,
    /// The unit's items, with included files in place.
    pub items: Vec<Item>,
    /// For a program in the book's notation (`book::lower`): its stores and its tree.
    pub book: Option<book::lower::BookItems>,
}

pub const DEFAULT_BUDGET: u64 = 10_000_000;

fn upper_camel(s: &str) -> String {
    s.split('_')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect()
}

impl Cx {
    pub fn new() -> (Cx, Env) {
        let sp = Span::call_site();
        let mk = |id: usize, name: &str, has_payload: bool, failure: bool| {
            Rc::new(TagDef {
                id,
                name: name.to_string(),
                payload: Default::default(),
                has_payload,
                failure,
                user: false,
                impls: Default::default(),
                span: sp,
            })
        };
        let tags = vec![
            mk(0, "true", false, false),
            mk(1, "false", false, false),
            mk(2, "Some", true, false),
            mk(3, "None", false, false),
            mk(4, "Pending", false, false),
            mk(5, "Mismatch", true, true),
            mk(6, "Missing", true, true),
        ];
        *tags[2].payload.borrow_mut() = Some(types::any());
        *tags[5].payload.borrow_mut() = Some(Rc::new(Desc::Site));
        *tags[6].payload.borrow_mut() = Some(types::any());
        let d_bool = union_of(vec![Rc::new(Desc::Tag(tags[0].clone(), None)), Rc::new(Desc::Tag(tags[1].clone(), None))]);
        let mut cx = Cx {
            terms: vec![],
            term_desc: vec![],
            intern: Default::default(),
            gfacts: vec![],
            lfacts: vec![],
            typed_terms: BTreeSet::new(),
            local_type_facts: false,
            in_export_head: false,
            fold_acc_ty: None,
            pending_impls: vec![],
            alt_enums: vec![],
            nav_fields: vec![],
            type_impls: vec![],
            prelude_env: None,
            records: vec![],
            input_names: Default::default(),
            anon_sets: false,
            rust_types: Default::default(),
            nav_seen: Default::default(),
            checking: BTreeSet::new(),
            pending_payloads: vec![],
            quiet: 0,
            struct_fns: Default::default(),
            subject: None,
            struct_sets: Default::default(),
            whole_once: false,
            struct_src: Default::default(),
            memo_slots: BTreeSet::new(),
            deferrable: false,
            t_true: tags[0].clone(),
            t_false: tags[1].clone(),
            t_some: tags[2].clone(),
            t_none: tags[3].clone(),
            t_pending: tags[4].clone(),
            t_mismatch: tags[5].clone(),
            t_missing: tags[6].clone(),
            tags,
            extern_tys: vec![],
            extern_fns: vec![],
            templates: vec![],
            ports: vec![],
            lints: vec![],
            steps: 0,
            budget: DEFAULT_BUDGET,
            depth: 0,
            memo: Default::default(),
            sites: vec![],
            call_sites: vec![],
            frames: vec![],
            path: vec![],
            next_fn: 0,
            next_sym: 0,
            building: vec![],
            d_bool,
            d_int: None,
            sized: vec![],
            named_unions: vec![],
            manifest_dir: None,
        };
        let prelude = new_scope(None, ScopeKind::Plain);
        {
            let mut vars = prelude.vars.borrow_mut();
            for t in &cx.tags {
                let v = if t.has_payload { Value::Ctor(t.clone()) } else { Value::Tag(t.clone(), None) };
                vars.insert(t.name.clone(), Slot::Val(AV::Known(v)));
            }
            for (n, b) in prelude::BUILTINS {
                vars.insert(n.to_string(), Slot::Val(AV::Known(Value::Builtin(*b))));
            }
            vars.insert("show".into(), Slot::Val(AV::Known(prelude::show_behaviour())));
            // `true | false` is "or", so the set of both is given here
            vars.insert("Bool".into(), Slot::Val(AV::Known(Value::Type(cx.d_bool.clone()))));
            for (n, op) in [("__list_sum", ListOp::Sum), ("__list_sort", ListOp::Sort), ("__list_sort_by", ListOp::SortBy), ("__list_collect", ListOp::Collect)] {
                vars.insert(n.into(), Slot::Val(AV::Known(Value::Builtin(Builtin::Lists(op)))));
            }
            let text = prelude::TEXT_MODULE.iter().map(|(n, b)| (Value::kw(n), Value::Builtin(*b))).collect();
            vars.insert("text".into(), Slot::Val(AV::Known(Value::Map(Rc::new(text)))));
            for (n, d) in [
                ("Rational", Desc::Rational),
                ("Float64", Desc::F64),
                ("Float32", Desc::F32),
                ("Str", Desc::Str),
                ("Keyword", Desc::Keyword),
                ("Site", Desc::Site),
            ] {
                vars.insert(n.to_string(), Slot::Val(AV::Known(Value::Type(Rc::new(d)))));
            }
        }
        let src: TokenStream = prelude::PRELUDE_SRC.parse().expect("prelude tokenizes");
        let unit = graph_syntax::parse_core_unit(src).expect("prelude parses");
        let stmts: Vec<_> = unit
            .items
            .into_iter()
            .map(|i| match i {
                Item::Stmt(s) => s,
                _ => unreachable!(),
            })
            .collect();
        let r = cx.declare(&stmts, &prelude).and_then(|l| cx.force_all(&l, &prelude));
        if let Err(Stop::Diag(d)) = r {
            panic!("prelude failed: {} {}", d.code, d.msg);
        }
        for name in ["Int8", "Int16", "Int32", "Int64", "Int128", "UInt8", "UInt16", "UInt32", "UInt64"] {
            if let Ok(AV::Known(Value::Type(d))) = cx.lookup(name, &prelude, sp) {
                cx.sized.push((name.to_string(), d));
            }
        }
        if let Ok(AV::Known(Value::Type(d))) = cx.lookup("Int", &prelude, sp) {
            cx.d_int = Some(d);
        }
        cx.steps = 0;
        cx.lints.clear();
        cx.prelude_env = Some(prelude.clone());
        (cx, prelude)
    }

    fn budget_attr(attrs: &[graph_syntax::Attr]) -> u64 {
        attrs
            .iter()
            .find(|a| a.name == "budget")
            .and_then(|a| a.args.to_string().replace('_', "").parse().ok())
            .unwrap_or(DEFAULT_BUDGET)
    }

    fn load_includes(&mut self, unit: Unit, seen: &mut BTreeSet<PathBuf>, out: &mut Vec<Item>) -> R<()> {
        for item in unit.items {
            match item {
                Item::Include { path, span, as_name } => {
                    let base = self.manifest_dir.clone().unwrap_or_else(|| PathBuf::from("."));
                    let full = base.join(&path);
                    let canon = full.canonicalize().unwrap_or(full.clone());
                    if !seen.insert(canon) {
                        continue;
                    }
                    let text = match std::fs::read_to_string(&full) {
                        Ok(t) => t,
                        Err(e) => return err("E-INCLUDE", span, format!("cannot read `{}`: {e}", full.display())),
                    };
                    let ts: TokenStream = match text.parse() {
                        Ok(t) => t,
                        Err(e) => return err("E-INCLUDE", span, format!("cannot tokenize `{}`: {e}", full.display())),
                    };
                    let sub = graph_syntax::parse_unit(ts).map_err(|e| Stop::Diag(Diag { code: e.code, msg: e.msg, span: e.span }))?;
                    match as_name {
                        None => self.load_includes(sub, seen, out)?,
                        Some(name) => {
                            let mut inner = Vec::new();
                            self.load_includes(sub, seen, &mut inner)?;
                            out.extend(graph_syntax::as_module(inner, &name));
                        }
                    }
                }
                other => out.push(other),
            }
        }
        Ok(())
    }

    fn compile_unit(&mut self, unit: Unit, prelude: &Env) -> R<(Vec<Export>, Env, Vec<Item>)> {
        let mut items = Vec::new();
        self.load_includes(unit, &mut BTreeSet::new(), &mut items)?;
        let scope = new_scope(Some(prelude.clone()), ScopeKind::Plain);
        let bind = |cx: &Cx, name: &graph_syntax::Name, v: Value| -> R<()> {
            if graph_syntax::RESERVED.contains(&name.name.as_str()) {
                return err("E-SYNTAX", name.span, format!("`{}` is a reserved word", name.name));
            }
            if cx.is_bound(&name.name, &scope) {
                return err("E-REBOUND", name.span, format!("`{}` is already bound; nothing is ever shadowed", name.name));
            }
            scope.vars.borrow_mut().insert(name.name.clone(), Slot::Val(AV::Known(v)));
            Ok(())
        };
        let mut stmts = Vec::new();
        let mut tag_decls = Vec::new();
        let mut extern_decls = Vec::new();
        let mut exports = Vec::new();
        for item in &items {
            match item {
                Item::Tag(t) => {
                    if let Some(a) = t.attrs.iter().find(|a| a.name == "rust") {
                        self.rust_types.insert(t.name.name.clone(), a.args.clone());
                    }
                    let failure = t.attrs.iter().any(|a| a.name == "failure");
                    let def = self.new_tag(&t.name.name, t.payload.is_some(), failure, true, t.name.span);
                    let v = if t.payload.is_some() { Value::Ctor(def.clone()) } else { Value::Tag(def.clone(), None) };
                    bind(self, &t.name, v)?;
                    tag_decls.push((def, t));
                }
                Item::ExternType { name, path } => {
                    let e = Rc::new(ExternTy {
                        id: self.extern_tys.len(),
                        name: name.name.clone(),
                        path: path.as_ref().map(|p| p.to_string()).unwrap_or_else(|| name.name.clone()),
                        tokens: path.clone().unwrap_or_else(|| proc_macro2::Ident::new(&name.name, name.span).into_token_stream2()),
                    });
                    self.extern_tys.push(e.clone());
                    bind(self, name, Value::Type(Rc::new(Desc::Extern(e))))?;
                }
                Item::ExternFn { name, ty, path } => {
                    let i = self.extern_fns.len();
                    self.extern_fns.push(ExternFn {
                        name: name.name.clone(),
                        path: path.as_ref().map(|p| p.to_string()).unwrap_or_else(|| name.name.clone()),
                        tokens: path.clone().unwrap_or_else(|| proc_macro2::Ident::new(&name.name, name.span).into_token_stream2()),
                        inputs: vec![],
                        result: types::any(),
                        dependent: None,
                        span: name.span,
                    });
                    bind(self, name, Value::Extern(i))?;
                    extern_decls.push((i, ty));
                }
                Item::Stmt(s) => {
                    if let (Some(a), graph_syntax::Binder::Name(n)) = (s.attrs.iter().find(|a| a.name == "rust"), &s.binder) {
                        self.rust_types.insert(n.name.clone(), a.args.clone());
                    }
                    stmts.push(s.clone())
                }
                Item::Export { attrs, name, as_name } => exports.push((attrs, name, as_name)),
                Item::Impl { .. } => {}
                Item::Include { .. } => unreachable!(),
            }
        }
        let lazies = self.declare(&stmts, &scope)?;
        for (def, t) in &tag_decls {
            if let Some(p) = &t.payload {
                self.pending_payloads.push((def.id, p.clone(), scope.clone()));
            }
            if let Some(im) = &t.impls {
                self.pending_impls.push((def.id, im.clone(), scope.clone()));
            }
        }
        for (def, _) in &tag_decls {
            self.ensure_payload(def)?;
        }
        for (i, ty) in extern_decls {
            let d = self.eval_type(ty, &scope)?;
            match &*d {
                Desc::FnT { inputs, result, .. } => {
                    self.extern_fns[i].inputs = inputs.iter().map(|x| x.1.clone()).collect();
                    self.extern_fns[i].result = result.clone();
                    if let graph_syntax::ExprKind::FnType(input, res) = &ty.kind {
                        let names = eval::fn_type_names(input);
                        if names.iter().any(|n| n.is_some()) {
                            self.extern_fns[i].dependent = Some((res.clone(), scope.clone(), names));
                        }
                    }
                }
                _ => return err("E-PORT-TYPE", ty.span, "a Rust function is declared with its type: `fn (A, B) => C`"),
            }
        }
        for item in &items {
            if let Item::Impl { ty, impls } = item {
                let d = self.eval_type(ty, &scope)?;
                let fs = self.impl_map(impls, &scope)?;
                self.type_impls.push((d, fs));
            }
        }
        for l in &lazies {
            self.steps = 0;
            self.budget = Self::budget_attr(&l.stmt.attrs);
            self.force_all(std::slice::from_ref(l), &scope)?;
        }
        // unions of tags bound at unit level become generated enums (spec 15.5)
        for l in &lazies {
            if let (graph_syntax::Binder::Name(n), LazyState::Done(AV::Known(v))) = (&l.stmt.binder, &*l.state.borrow()) {
                if let Ok(d) = self.lift(v, n.span) {
                    if let Some(vals) = types::alt_values(&d) {
                        // a closed set of known values: variants are named after the unit-level
                        // names bound to those values
                        let (mut alts, mut alt_spans) = (Vec::new(), Vec::new());
                        for (i, val) in vals.into_iter().enumerate() {
                            let found = lazies.iter().find_map(|m| match (&m.stmt.binder, &*m.state.borrow()) {
                                (graph_syntax::Binder::Name(b), LazyState::Done(AV::Known(x))) if x == &val => Some((b.name.clone(), b.span)),
                                _ => None,
                            });
                            alt_spans.push(found.as_ref().map_or(n.span, |f| f.1));
                            alts.push((found.map(|f| upper_camel(&f.0)).unwrap_or_else(|| format!("V{i}")), val));
                        }
                        self.alt_enums.push(AltEnum { name: n.name.clone(), span: n.span, desc: d.clone(), alts, alt_spans });
                        l.used.set(true);
                        continue;
                    }
                    if let Desc::Union(ms) = &*d {
                        if ms.iter().all(|m| matches!(&**m, Desc::Tag(k, _) if k.user)) {
                            self.named_unions.push((n.name.clone(), d.clone()));
                            l.used.set(true);
                        }
                    }
                }
            }
        }
        // every named set is known now: from here a set nobody named gets its own enum
        self.anon_sets = true;
        // functions with untyped inputs that were never applied
        for l in &lazies {
            if let Some(def) = &*l.fn_def.borrow() {
                if def.params.iter().any(|p| p.ty.is_none()) && !def.applied.get() {
                    self.lint("unchecked_function", def.span, "this struct has a field that may be anything and is never used, so it was never checked");
                }
            }
        }
        let mut out = Vec::new();
        for (attrs, name, as_name) in exports {
            self.steps = 0;
            self.budget = Self::budget_attr(attrs);
            let v = self.lookup(&name.name, &scope, name.span)?;
            match v {
                AV::Known(Value::Fn(c)) => {
                    // a struct declared as a type is exported as what waits for its fields
                    let c = match self.struct_src.get(&c.def.id).cloned() {
                        Some((waiting, env)) => match self.eval(&waiting, &env)? {
                            AV::Known(Value::Fn(w)) => {
                                self.struct_fns.insert(w.def.id);
                                w
                            }
                            _ => c,
                        },
                        None => c,
                    };
                    let rust_name = as_name.as_ref().map(|n| n.name.clone()).unwrap_or_else(|| upper_camel(&name.name));
                    let sp = as_name.as_ref().map(|n| n.span).unwrap_or(name.span);
                    self.deferrable = true;
                    let g = self.export_graph(&c, rust_name, sp);
                    self.deferrable = false;
                    out.push(Export::Graph(g?));
                }
                AV::Known(v) if matches!(v, Value::Num(_) | Value::F64(_) | Value::F32(_) | Value::Str(_)) || self.as_bool(&v).is_some() => {
                    let rust_name = as_name.as_ref().map(|n| n.name.clone()).unwrap_or_else(|| name.name.to_uppercase());
                    out.push(Export::Const { rust_name, value: v, span: name.span });
                }
                _ => return err("E-EXPORT", name.span, "what is exported is a struct with fields not yet known, each with its set stated, or a known number, text or Bool"),
            }
        }
        self.unused_bindings(&lazies);
        Ok((out, scope, items))
    }

    fn export_graph(&mut self, c: &Rc<Closure>, rust_name: String, span: Span) -> R<GraphExport> {
        if c.remaining().len() != c.def.params.len() || c.def.params.iter().any(|p| p.ty.is_none()) {
            return err("E-EXPORT", span, "every field of an exported struct that is not yet known must say what set it is in");
        }
        self.ports.clear();
        let tscope = new_scope(Some(c.env.clone()), ScopeKind::Plain);
        let mut args = Vec::new();
        self.in_export_head = true;
        for (i, p) in c.def.params.iter().enumerate() {
            let d = self.eval_type(p.ty.as_ref().unwrap(), &tscope)?;
            let (kind, ty, source, start) = match &*d {
                Desc::Events(t) => (PortKind::Events, Rc::new(Desc::VecT(vec![], Some(t.clone()))), None, None),
                Desc::Kept(t, s) => (PortKind::Kept, t.clone(), None, Some(s.clone())),
                Desc::Source(k, v) => (PortKind::Source, d.clone(), Some((k.clone(), v.clone())), None),
                _ => (PortKind::Value, d.clone(), None, None),
            };
            self.ports.push(Port { name: p.name.clone(), kind, ty: ty.clone(), source, start, span: p.span });
            let av = if kind == PortKind::Source {
                AV::Source(i)
            } else {
                let t = self.term(Term::Port(i), ty.clone());
                self.mk_res(t, ty, p.span)?
            };
            tscope.vars.borrow_mut().insert(p.name.clone(), Slot::Val(av.clone()));
            args.push(av);
        }
        let r = self.run_body(c, &args);
        self.in_export_head = false;
        let r = r?;
        let mut outs: Vec<(String, AV)> = Vec::new();
        // a value of a declared type is one value, not a set of outputs
        let typed = |k: &Value| matches!(k, Value::Kw(n) if &**n == "type");
        let keyed = match &r {
            AV::Known(Value::Map(m)) if m.keys().any(typed) => None,
            AV::PMap(pm) if pm.entries.keys().any(typed) => None,
            AV::Known(Value::Map(m)) if !m.is_empty() && m.keys().all(|k| matches!(k, Value::Kw(_))) => {
                Some(m.iter().map(|(k, v)| (k.clone(), AV::Known(v.clone()))).collect::<Vec<_>>())
            }
            AV::PMap(pm) if pm.rest.is_none() && !pm.entries.is_empty() && pm.entries.keys().all(|k| matches!(k, Value::Kw(_))) => {
                Some(pm.entries.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            }
            _ => None,
        };
        let from_struct = self.struct_fns.contains(&c.def.id);
        match keyed {
            Some(es) => {
                for (k, v) in es {
                    let Value::Kw(n) = k else { continue };
                    // The fields that arrive from outside are the inputs; the others are
                    // outputs. `next` holds what the kept fields will be at the next settle.
                    if from_struct && self.ports.iter().any(|p| p.name == *n) {
                        continue;
                    }
                    if from_struct && &*n == "next" {
                        let Some(pm) = Self::to_pmap(&v) else {
                            return err("E-EXPORT", span, "`next` is a struct: one field for each kept field");
                        };
                        for (k2, v2) in &pm.entries {
                            let Value::Kw(n2) = k2 else { continue };
                            if !self.ports.iter().any(|p| p.kind == PortKind::Kept && p.name == **n2) {
                                return err("E-EXPORT", span, format!("`next.{n2}` is given, but `{n2}` is not a kept field"));
                            }
                            outs.push((n2.to_string(), v2.clone()));
                        }
                        continue;
                    }
                    outs.push((n.to_string(), v));
                }
            }
            None => outs.push(("value".to_string(), r)),
        }
        let mut outputs = Vec::new();
        for (name, av) in outs {
            if let Some(p) = self.ports.iter().find(|p| p.kind == PortKind::Kept && p.name == name) {
                let (t, sp) = (p.ty.clone(), p.span);
                self.obligation(&av, &t, sp)?;
            }
            let term = self.materialize(&av, span)?;
            let desc = match &av {
                AV::Res(_, d) => d.clone(),
                _ => self.term_desc[term as usize].clone(),
            };
            outputs.push(Output { name, term, desc });
        }
        for p in &self.ports {
            if p.kind == PortKind::Kept && !outputs.iter().any(|o| o.name == p.name) {
                return err("E-EXPORT", p.span, format!("the kept field `{}` needs `next: {{ {}: ... }}` to say what it is at the next settle", p.name, p.name));
            }
        }
        let ports = std::mem::take(&mut self.ports);
        let mut ge = GraphExport { rust_name, ports, outputs, doors: vec![], source_doors: vec![], span };
        self.ports = std::mem::take(&mut ge.ports);
        let r = graph::door_tests(self, &mut ge);
        ge.ports = std::mem::take(&mut self.ports);
        r?;
        Ok(ge)
    }
}

/// Compile one unit. On failure the first error is returned; lints are in `Compiled::cx`.
pub fn compile(ts: TokenStream, manifest_dir: Option<PathBuf>) -> Result<Compiled, Diag> {
    let unit = graph_syntax::parse_unit(ts).map_err(|e| Diag { code: e.code, msg: e.msg, span: e.span })?;
    let (mut cx, prelude) = Cx::new();
    cx.manifest_dir = manifest_dir;
    match cx.compile_unit(unit, &prelude) {
        Ok((exports, unit_env, items)) => Ok(Compiled { cx, exports, unit_env, items, book: None }),
        Err(Stop::Diag(d)) => Err(d),
        Err(Stop::Exit(_)) => Err(Diag { code: "E-QUESTION-OUTSIDE", msg: "`?` occurs outside any function".into(), span: Span::call_site() }),
    }
}
