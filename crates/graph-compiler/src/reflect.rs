//! What the compiler knows, as data.
//!
//! Every value answers `.type`. Two more fields make a definition readable without any
//! special function:
//!
//! * `f.inputs` is a function's inputs as values that are not known yet (one value for a
//!   function of one input, a map of them by name otherwise). Applying the function to
//!   them gives its result with nothing filled in.
//! * `v.graph` is how a value is computed, as plain data: every step, each after the
//!   steps it reads, the last one being the value itself.
//!
//! ```text
//! ((op = "input", text = "km", reads = ()), (op = "div", text = "", reads = (0, 1)), ...)
//! ```
//!
//! Whatever the compiler could work out is already gone from it. With these,
//! `graph_of = (f) -> (f(f.inputs).graph)` is an ordinary function, and naming, laying
//! out and drawing a graph are ordinary code (the HTML library's `graph_view`).

use crate::cx::*;
use crate::value::*;
use proc_macro2::Span;
use std::collections::BTreeMap;
use std::rc::Rc;

fn short(v: &Value) -> String {
    match v {
        Value::F64(x) => {
            let s = format!("{x:.4}");
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        }
        Value::Str(s) => format!("{:?}", &**s),
        Value::Kw(k) => k.to_string(),
        other => {
            let s = other.to_string();
            if s.chars().count() > 18 { format!("{}…", s.chars().take(17).collect::<String>()) } else { s }
        }
    }
}

fn op_name(op: Op) -> String {
    match op {
        Op::Wrap { .. } => "wrap".into(),
        Op::Saturate { .. } => "saturate".into(),
        Op::Text(t) => format!("text_{t:?}").to_lowercase(),
        Op::List(l) => format!("list_{l:?}").to_lowercase(),
        other => format!("{other:?}").to_lowercase(),
    }
}

impl Cx {
    /// `f.inputs`.
    pub(crate) fn fn_inputs(&mut self, c: &Rc<Closure>, span: Span) -> R<AV> {
        let mut entries = BTreeMap::new();
        let mut only = None;
        // the fields of a declared type, if this is one's constructor
        let mut fields: Option<BTreeMap<Value, Rc<Desc>>> = None;
        if let Some(n) = &c.def.name {
            let set = format!("__set_{n}");
            if self.is_bound(&set, &c.env) {
                if let AV::Known(Value::Type(d)) = self.lookup(&set, &c.env, span)? {
                    let mut base = d;
                    while let Desc::Refine(b, _) = &*base.clone() {
                        base = b.clone();
                    }
                    if let Desc::MapT(mt) = &*base {
                        fields = Some(mt.entries.iter().map(|(k, e)| (k.clone(), e.1.clone())).collect());
                    }
                }
            }
        }
        // a field read from a function depends on what that function depends on
        let mut inherited: Option<Rc<PMapV>> = None;
        if self.is_bound("__open", &c.env) {
            if let AV::Known(Value::Fn(o)) = self.lookup("__open", &c.env, span)? {
                if let AV::PMap(pm) = self.fn_inputs(&o, span)? {
                    inherited = Some(pm);
                }
            }
        }
        for p in &c.def.params {
            if p.ty.is_none() {
                if let Some(v) = inherited.as_ref().and_then(|pm| pm.entries.get(&Value::kw(&p.name))) {
                    only = Some(v.clone());
                    entries.insert(Value::kw(&p.name), v.clone());
                    continue;
                }
            }
            let mut d = match &p.ty {
                Some(ty) => self.eval_type(ty, &c.env)?,
                // a declared type says what its fields hold; otherwise nothing is known
                None => fields.as_ref().and_then(|f| f.get(&Value::kw(&p.name)).cloned()).unwrap_or_else(crate::types::any),
            };
            // what an input of this kind looks like to the function
            d = match &*d {
                Desc::Events(t) => Rc::new(Desc::VecT(vec![], Some(t.clone()))),
                Desc::Kept(t, _) => t.clone(),
                _ => d,
            };
            self.next_sym += 1;
            let t = self.term(Term::Sym(self.next_sym), d.clone());
            self.input_names.insert(t, p.name.clone());
            let v = self.mk_res(t, d, p.span)?;
            only = Some(v.clone());
            entries.insert(Value::kw(&p.name), v);
        }
        let _ = only;
        Ok(AV::PMap(Rc::new(PMapV { entries, rest: None })))
    }

    /// `v.graph`.
    pub(crate) fn graph_of_value(&mut self, v: &AV, span: Span) -> R<AV> {
        let root = self.materialize(v, span)?;
        let names = self.input_names.clone();
        let outputs = [((), root)];
        // every step the outputs need, each after what it reads
        struct Node {
            op: String,
            text: String,
            reads: Vec<TermId>,
        }
        let mut nodes: BTreeMap<TermId, Node> = BTreeMap::new();
        let mut order: Vec<TermId> = Vec::new();
        fn visit(cx: &Cx, t: TermId, names: &BTreeMap<TermId, String>, nodes: &mut BTreeMap<TermId, Node>, order: &mut Vec<TermId>) {
            if nodes.contains_key(&t) {
                return;
            }
            let term = &cx.terms[t as usize];
            let mut reads = term.children();
            let (op, text): (String, String) = match term {
                Term::Sym(_) => ("input".into(), names.get(&t).cloned().unwrap_or_default()),
                Term::Port(i) => ("input".into(), cx.ports.get(*i).map(|p| p.name.clone()).unwrap_or_default()),
                Term::Param(..) => ("element".into(), String::new()),
                Term::Const(v) => ("constant".into(), short(v)),
                Term::Prim(Op::Format, a) => {
                    // the format text belongs to the step; it is not something it reads
                    let text = match &cx.terms[a[0] as usize] {
                        Term::Const(Value::Str(s)) => s.to_string(),
                        _ => String::new(),
                    };
                    reads.remove(0);
                    ("format".into(), text)
                }
                Term::Prim(op, _) => (op_name(*op), String::new()),
                Term::Select(..) => ("if".into(), String::new()),
                Term::TagIs(_, k) => (
                    "is".into(),
                    match k {
                        TagKey::User(id) => cx.tags[*id].name.clone(),
                        TagKey::Alt(i) => format!("choice {i}"),
                        other => format!("{other:?}").to_lowercase(),
                    },
                ),
                Term::KeyIn(_, k) => ("has".into(), short(k)),
                Term::Same(..) => ("same".into(), String::new()),
                Term::MkTag(k, _) => ("tag".into(), cx.tags[*k].name.clone()),
                Term::Payload(_) => ("content".into(), String::new()),
                // the names of its fields, in the order of what it reads
                Term::MkRecord(es) => ("record".into(), es.iter().map(|e| short(&e.0)).collect::<Vec<_>>().join(" ")),
                Term::Field(_, k) => ("field".into(), short(k)),
                Term::Cast(_) => ("as".into(), String::new()),
                Term::Extern(i, _) => ("extern".into(), cx.extern_fns[*i].name.clone()),
                Term::Call(..) => ("call".into(), String::new()),
                Term::Each(kind, ..) => (format!("{kind:?}").to_lowercase(), String::new()),
                Term::SourceGet(..) => ("lookup".into(), String::new()),
                Term::Trap(_) => ("stop".into(), String::new()),
            };
            for r in &reads {
                visit(cx, *r, names, nodes, order);
            }
            nodes.insert(t, Node { op, text, reads });
            order.push(t);
        }
        for (_, t) in &outputs {
            visit(self, *t, &names, &mut nodes, &mut order);
        }
        let at: BTreeMap<TermId, usize> = order.iter().enumerate().map(|(i, t)| (*t, i)).collect();
        let int = |n: usize| Value::int(n as i64);
        let record = |fields: Vec<(&str, Value)>| Value::Map(Rc::new(fields.into_iter().map(|(k, v)| (Value::kw(k), v)).collect()));
        let node_vals: Vec<Value> = order
            .iter()
            .map(|t| {
                let n = &nodes[t];
                record(vec![("op", Value::str(&n.op)), ("text", Value::str(&n.text)), ("reads", Value::vector(n.reads.iter().map(|r| int(at[r])).collect()))])
            })
            .collect();
        Ok(AV::Known(Value::vector(node_vals)))
    }
}
