//! A struct Rust runs, written demand-driven (the designer, 2026-11-24, OPEN_QUESTIONS 81):
//! its inputs are kept once, in its `…Inputs`; every step a getter may need is a
//! `core::cell::OnceCell`, worked out on first read through the getters of the steps it
//! reads, so that reading one output works out only what it needs; `update` changes the
//! inputs at once, tests the struct's conditions, and forgets only the steps that read an
//! input that changed (straight code from the static dependency graph). A struct with kept
//! fields moves to its next instant with `step`.
//!
//! `OnceCell` makes the struct `!Sync`; a `Sync` variant would keep each step in a
//! `std::sync::OnceLock`, with the same code.
//!
//! Structs that may trap or that call templates are written as before (`graph_pass`).
//! Target: `tests/targets/` (all of them but those).

use super::*;
use crate::book::InfoKind;
use graph_compiler::value::ListOp;

impl<'c> Gen<'c> {
    /// The struct, demand-driven: its type items, its `impl` pushed to the helpers. `None`
    /// when it is one `graph_pass` writes (it may trap, or it calls templates).
    pub(crate) fn lazy_pass(&mut self, ge: &GraphExport) -> G<Option<TokenStream>> {
        let rt = rt();
        let (roots, out_reprs) = self.output_roots(ge)?;
        // (a template that asks for its own answers is a `fn` that recurses, given its table,
        // where it can be one: `answered_calls`; else the struct is settled)
        let Some(answered) = self.answered_calls(&roots) else {
            return Ok(None);
        };
        self.tpls.answered = answered;
        let roots = self.roots_as_answers(roots);
        // the templates whose asks are not seen to end mark the givens they work on, and an
        // output that is such a template's answer is a `Result` (`Err`: it needs itself); one
        // read anywhere else is settled, where `TemplateMemo` traps
        let tpls: Vec<usize> = self.tpls.answered.keys().copied().collect();
        self.tpls.asking = tpls.into_iter().filter(|&t| !self.asks_end(t)).collect();
        let mut asked_roots: BTreeSet<TermId> = BTreeSet::new();
        if !self.tpls.asking.is_empty() {
            for (o, &root) in roots.iter().enumerate() {
                if let Some(tpl) = self.asking_answer(root) {
                    // (the template's answer at the struct's own type, read as it is)
                    let rr = diag(self.cx.repr_of(&self.cx.templates[tpl].result.clone(), ge.span))?;
                    if rr != out_reprs[o] || !self.is_copy(&rr) {
                        return Ok(None);
                    }
                    asked_roots.insert(root);
                } else if self.reaches_asking(root) {
                    return Ok(None);
                }
            }
            // (only as an output of its own, not inside a struct the struct gives out)
            for l in &ge.listed {
                if let graph_compiler::Shape::Struct { .. } = &l.shape {
                    let mut inside = Vec::new();
                    whole_leaves(&l.shape, &mut Vec::new(), &mut |o, _| inside.push(roots[o]));
                    if inside.iter().any(|t| asked_roots.contains(t)) {
                        return Ok(None);
                    }
                }
            }
        }
        self.span = ge.span;
        self.out.clauses.clear();
        self.maps.gets.clear();
        self.out.guards_seen.clear();
        self.out.clause_lets.clear();
        self.refuse.refusals.clear();
        self.refuse.owner = ge.name.clone();
        self.out.whole.clear();
        self.slot_opt.clear();
        self.nonzero.clear();
        let name = Ident::new(&ge.rust_name, ge.span);
        let inputs_name = Ident::new(&format!("{}Inputs", ge.rust_name), ge.span);
        let outputs_name = Ident::new(&format!("{}Outputs", ge.rust_name), ge.span);
        let p = self.settle_plan(&roots)?;

        // the inputs' types: a set narrower than its Rust type is a type of its own
        self.port_nt.clear();
        let mut no_door: BTreeSet<usize> = BTreeSet::new();
        for (i, tpl) in ge.doors.clone() {
            let port = &ge.ports[i];
            let body = self.cx.templates[tpl].body;
            if body.is_none_or(|b| self.cx.term_const_bool(b) == Some(true)) {
                no_door.insert(i);
                continue;
            }
            let named = self
                .set_of
                .iter()
                .find(|x| x.0 == ge.rust_name && !x.1 && x.2 == i)
                .map(|x| x.3.clone());
            if let Some(id) = self.newtype(&port.ty, tpl, &port.name, &ge.rust_name, named.as_deref(), port.span)? {
                self.port_nt.insert(i, id);
                no_door.insert(i);
            }
        }
        // (a door left is one this way of writing does not take)
        if ge.doors.iter().any(|d| !no_door.contains(&d.0)) {
            return Ok(None);
        }
        // (codegen loop 6, README "Conventions" 5) a map of a set the program names is that
        // name: an alias of the map's type, written once
        // (codegen loop 6) how long an input's set lets it be
        self.port_len_max.clear();
        for (i, tpl) in ge.doors.clone() {
            if let Some(b) = self.cx.templates[tpl].body {
                if let Some(n) = test_len_max(self, tpl, b) {
                    self.port_len_max.insert(i, n);
                }
            }
        }
        self.port_alias.clear();
        for (i, port) in ge.ports.iter().enumerate() {
            if self.port_nt.contains_key(&i) {
                continue;
            }
            let pr = diag(self.cx.repr_of(&port.ty, port.span))?;
            if !matches!(pr, Repr::Map(..) | Repr::HashMap(..)) {
                continue;
            }
            let Some(set) = self.set_of.iter().find(|x| x.0 == ge.rust_name && !x.1 && x.2 == i).map(|x| x.3.clone())
            else {
                continue;
            };
            let name = graph_compiler::book::lower::upper_camel(&set);
            let ty = self.ty(&pr);
            // (the program's name for the set is the set's to take, as `newtype`'s is: the
            // store the compiler keeps for it is written as no item of its own)
            let taken = self.names.newtypes.iter().any(|x| x.1 == name) || self.plain_types.iter().any(|t| t.name == name);
            if taken {
                continue;
            }
            let id = format_ident!("{}", name, span = port.span);
            if !self.names.out_types.iter().any(|x| x.0 == name) {
                let doc = format!(" `{set}`, the set the program names.");
                self.names.out_types.push((name, quote!(#[doc = #doc] pub type #id = #ty;)));
            }
            self.port_alias.insert(i, id);
        }
        let any_check = !ge.checks.is_empty();
        // (a local named for an input that is a keyword of Rust takes the generator's `_`)
        self.port_fields = ge
            .ports
            .iter()
            .map(|p| match is_keyword(&p.name) {
                true => Ident::new(&format!("{}_", p.name), p.span),
                false => Ident::new(&p.name, p.span),
            })
            .collect();
        let (checks, _, check_memo) = self.door_conditions(ge)?;
        if check_memo {
            return Ok(None);
        }

        // an output of a set that is a type of its own: made by the struct
        let out_nt: Vec<Option<Ident>> = (0..ge.outputs.len())
            .map(|o| {
                self.set_of
                    .iter()
                    .find(|x| x.0 == ge.rust_name && x.1 && x.2 == o)
                    .and_then(|x| self.names.newtype_sets.iter().find(|n| n.0 == x.3))
                    .and_then(|(_, id)| self.names.newtypes.iter().find(|n| n.1 == *id && n.2))
                    .map(|n| n.1.clone())
                    .filter(|_| self.is_copy(&out_reprs[o]))
            })
            .collect();

        // names: the struct's methods, the outputs, then the steps
        let mut taken: BTreeSet<String> = ["inputs", "new", "update", "step", "to_outputs", "check"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        for l in &ge.listed {
            taken.insert(l.name.clone());
        }
        for k in &self.out.known {
            taken.insert(k.name.clone());
        }
        let fresh = |want: String, taken: &mut BTreeSet<String>| -> Ident {
            let mut n = want;
            while !taken.insert(n.clone()) {
                n.push('_');
            }
            format_ident!("{}", n)
        };
        self.names.slot_names.clear();
        // an output that is an input as it is given (`shown: selected`): lent from the
        // inputs, no step of its own
        let mut lent: BTreeMap<TermId, usize> = BTreeMap::new();
        for (o, r) in roots.iter().enumerate() {
            if out_nt[o].is_some() || self.is_copy(&out_reprs[o]) {
                continue;
            }
            if let Some(i) = self.input_as_given(*r, &ge.ports) {
                lent.insert(*r, i);
            }
        }
        // an output whose getter is its step's own: the step is named as the output
        let mut public: BTreeMap<TermId, Ident> = BTreeMap::new();
        for l in &ge.listed {
            let graph_compiler::Shape::Out(o) = &l.shape else { continue };
            let own = out_nt[*o].is_none() && p.slots.contains(&roots[*o]) && !lent.contains_key(&roots[*o]);
            if own && !public.contains_key(&roots[*o]) {
                let id = Ident::new(&l.name, self.src.output(ge.span, &l.name));
                public.insert(roots[*o], id.clone());
                self.names.slot_names.insert(roots[*o], id);
            }
        }
        for t in &p.order {
            if !self.names.slot_names.contains_key(t) {
                let n = fresh(self.term_name(*t), &mut taken);
                self.names.slot_names.insert(*t, n);
            }
        }

        // a step only a listed struct is made of, that nothing else reads, is worked out in
        // the struct's own cell (no cell of its own)
        let mut in_struct: BTreeSet<TermId> = BTreeSet::new();
        for l in &ge.listed {
            if let graph_compiler::Shape::Struct { .. } = &l.shape {
                whole_leaves(&l.shape, &mut Vec::new(), &mut |o, _| {
                    in_struct.insert(roots[o]);
                });
            }
        }
        let read_elsewhere = |t: &TermId| -> bool {
            p.order.iter().any(|x| p.reads_slots[x].contains(t))
                || ge.listed.iter().any(|l| matches!(&l.shape, graph_compiler::Shape::Out(o) if roots[*o] == *t))
        };
        let mut leaf_count: BTreeMap<TermId, usize> = BTreeMap::new();
        for l in &ge.listed {
            whole_leaves(&l.shape, &mut Vec::new(), &mut |o, _| {
                *leaf_count.entry(roots[o]).or_default() += 1;
            });
        }
        let inline: BTreeSet<TermId> = in_struct
            .iter()
            .copied()
            .filter(|t| p.slots.contains(t) && !read_elsewhere(t) && leaf_count.get(t) == Some(&1))
            .collect();
        let mut inline_exprs: BTreeMap<String, TokenStream> = BTreeMap::new();

        // a map read only where its pairs give no name two values, and that test: one cell,
        // `None` when a name comes with two values (`option_maps`), when every step that
        // reads the map reads it only on that side of a choice (no step between)
        for (m, _) in self.maps.option_maps.clone() {
            if !p.slots.contains(&m) {
                continue;
            }
            self.maps.option_live.insert(m);
            let ok = p.order.iter().filter(|s| **s != m && p.reads_slots[s].contains(&m)).all(|s| {
                let mut seen = BTreeSet::new();
                let mut stack = vec![*s];
                while let Some(t) = stack.pop() {
                    if t == m {
                        return false;
                    }
                    if !seen.insert(t) || (t != *s && p.slots.contains(&t)) {
                        continue;
                    }
                    if let Term::Select(c, x, y) = self.cx.terms[t as usize] {
                        if let Some((gm, unique_is_a)) = self.option_guard(c) {
                            if gm == m {
                                stack.push(c);
                                stack.push(if unique_is_a { y } else { x });
                                continue;
                            }
                        }
                    }
                    stack.extend(self.cx.terms[t as usize].children());
                }
                true
            });
            if !ok {
                self.maps.option_live.remove(&m);
            }
        }

        // a text with some characters replaced, only written into other texts (`format`s):
        // replaced as it is written into each, never made (no cell, no `String`)
        let slot_readers: BTreeMap<TermId, Vec<TermId>> = p
            .order
            .iter()
            .map(|t| (*t, p.order.iter().copied().filter(|x| p.reads_slots[x].contains(t)).collect()))
            .collect();
        let mut displayed: BTreeSet<TermId> = BTreeSet::new();
        for t in &p.order {
            if !public.contains_key(t) && !inline.contains(t) && guard_is_true(&p.guards[t]) && self.displayed_only(*t, &slot_readers) {
                displayed.insert(*t);
            }
        }
        let mut hp = p.clone();
        for t in &displayed {
            hp.slots.remove(t);
        }

        // the steps: a cell each, worked out on first read
        self.lazy = true;
        let cx = Ctx {
            plan: &hp,
            tpl: None,
            leaves: &[],
            ports: &ge.ports,
            locals: false,
        };
        let mut fields = vec![quote!(inputs: #inputs_name)];
        // the cells, in the order the struct keeps them (`impl_graph!(…, cells [..])`)
        let mut cell_names: Vec<Ident> = Vec::new();
        let mut inits = vec![quote!(inputs)];
        let mut methods: Vec<TokenStream> = Vec::new();
        let mut celled: BTreeSet<TermId> = BTreeSet::new();
        // (round 5) the steps that are one of some known texts, lent as `&'static str`
        let mut static_steps: BTreeSet<TermId> = BTreeSet::new();
        // the outputs that are a part of an input as it is given (`xs[a..b]`), read by no other
        // step: lent as a slice of the input at each read (no cell, nothing copied)
        let mut lent_parts: BTreeSet<TermId> = BTreeSet::new();
        // a step one other step reads, and nothing else: a local of that step's own work
        let readers = |t: &TermId| -> Vec<TermId> { p.order.iter().copied().filter(|x| p.reads_slots[x].contains(t)).collect() };
        // a step that only reads (a field of an input, an input at another type): no step,
        // read where it is used
        let mut read_only: BTreeSet<TermId> = BTreeSet::new();
        for t in &p.order {
            if !public.contains_key(t) && !inline.contains(t) && guard_is_true(&p.guards[t]) && reads_only(self, *t, &p) {
                let tr = self.repr(*t)?;
                if self.is_copy(&tr) {
                    read_only.insert(*t);
                }
            }
        }
        // the inputs a step reads, through the steps it reads
        let inputs_of = |t: TermId| -> BTreeSet<usize> {
            let mut out = BTreeSet::new();
            let (mut stack, mut seen) = (vec![t], BTreeSet::new());
            while let Some(x) = stack.pop() {
                if seen.insert(x) {
                    out.extend(p.reads_ports[&x].iter().copied());
                    stack.extend(p.reads_slots[&x].iter().copied());
                }
            }
            out
        };
        let mut hosted: BTreeSet<TermId> = BTreeSet::new();
        // (a step worked out in the steps that read it, hosted or placed, is the postlude's
        // choice, `postlude.inlining`: in `Debug` every step is a getter of its own)
        let inlining = self.cx.inlining.once == graph_compiler::Naming::Inlined;
        for t in p.order.iter().filter(|_| inlining) {
            let rs = readers(t);
            if read_only.contains(t) || displayed.contains(t) {
                continue;
            }
            // a cheap step several steps read, each of which reads every input it reads: worked
            // out again in each of them (a number or a Bool; one of some known texts has its
            // own way, a `&'static str` lent at each read) (it is worked out again exactly when one of them is;
            // a cell costs more than the few operations it saves)
            let several = rs.len() > 1
                && !rs.contains(t)
                && self.repr(*t).is_ok_and(|r| self.is_copy(&r))
                && !self.is_static_text(*t)
                && self.is_cheap(*t, &p)
                && rs.iter().all(|r| inputs_of(*r).is_superset(&inputs_of(*t)));
            if several
                && !inline.contains(t)
                && !in_struct.contains(t)
                && !read_elsewhere_but_steps(&ge, &roots, t)
                && guard_is_true(&p.guards[t])
            {
                hosted.insert(*t);
                continue;
            }
            if rs.len() == 1
                && rs[0] != *t
                && !inline.contains(t)
                && !in_struct.contains(t)
                && !read_elsewhere_but_steps(&ge, &roots, t)
                && guard_is_true(&p.guards[t])
                && (self.is_cheap(*t, &p) || inputs_of(rs[0]) == inputs_of(*t))
            {
                // (a costly step keeps a cell: its reader may be worked out again alone; not
                // when the reader reads no input the step does not, as it is then worked out
                // again exactly when the step is)
                hosted.insert(*t);
            }
        }
        self.hosted_steps = hosted.clone();
        let mut bodies: Vec<(TermId, Ident, Repr, TokenStream, TokenStream)> = Vec::new();
        for t in p.order.clone() {
            let slot = self.names.slot_names[&t].clone();
            let tr = self.repr(t)?;
            let ty = self.ty(&tr);
            // (a map made in one pass with its test: `None` when a name comes twice)
            let ty = if self.maps.option_live.contains(&t) { quote!(::core::option::Option<#ty>) } else { ty };
            self.out.clauses.clear();
            self.maps.gets.clear();
            self.out.guards_seen.clear();
            let e = match self.expr(t, &cx, true) {
                Ok(e) => e,
                Err(e) => {
                    self.lazy = false;
                    self.hosted_steps.clear();
                    return Err(e);
                }
            };
            let lets = std::mem::take(&mut self.out.clause_lets);
            bodies.push((t, slot, tr, ty, quote!(#(#lets)* #e)));
        }
        // (round 5) a step one other step reads, at one place of its work, and only there:
        // written at that place (a guarded step too, worked out only where its reader
        // needs it); when it is cheap, or its reader reads no input it does not
        let mut placed: BTreeSet<TermId> = BTreeSet::new();
        for t in p.order.clone().into_iter().filter(|_| inlining) {
            let rs = readers(&t);
            if rs.len() != 1
                || rs[0] == t
                || hosted.contains(&t)
                || read_only.contains(&t)
                || displayed.contains(&t)
                || public.contains_key(&t)
                || inline.contains(&t)
                || in_struct.contains(&t)
                || read_elsewhere_but_steps(&ge, &roots, &t)
                || self.maps.option_live.contains(&t)
                // (a hosted step it reads is a local of the reader's work too: the reader reads it)
                || p.reads_slots[&t].iter().any(|x| (hosted.contains(x) && !p.reads_slots[&rs[0]].contains(x)) || displayed.contains(x))
                || !(self.is_cheap(t, &p) || inputs_of(rs[0]) == inputs_of(t))
            {
                continue;
            }
            let copy = self.repr(t).is_ok_and(|r| self.is_copy(&r));
            let slot = self.names.slot_names[&t].to_string();
            let Some(ri) = bodies.iter().position(|b| b.0 == rs[0]) else { continue };
            let Some(ti) = bodies.iter().position(|b| b.0 == t) else { continue };
            let (_, _, _, ty, work) = bodies[ti].clone();
            // (a cell's getter lends what it keeps: the value in place is lent too)
            let value = if copy { quote!({ let v: #ty = { #work }; v }) } else { quote!(&{ let v: #ty = { #work }; v }) };
            if let Some(b) = read_in_place(&bodies[ri].4, &slot, copy, &value) {
                bodies[ri].4 = b;
                placed.insert(t);
            }
        }
        let _ = &placed;
        // the steps something reads: what Rust reads (an output, a kept field's next value),
        // then each step the work of a step read names; a step nothing reads is not written
        // (the program may name a value its outputs are worked out without)
        let live = live_steps(self, &ge, &roots, &p, &bodies, &lent);
        let local_copy: BTreeMap<String, bool> = bodies
            .iter()
            .filter(|b| hosted.contains(&b.0))
            .map(|b| (b.1.to_string(), self.is_copy(&b.2)))
            .collect();
        let body_of: BTreeMap<TermId, (Ident, TokenStream, TokenStream)> =
            bodies.iter().map(|b| (b.0, (b.1.clone(), b.3.clone(), b.4.clone()))).collect();
        // the locals a step's work starts with: the hosted steps it reads, theirs first
        let prelude = |t: TermId| -> Vec<TokenStream> {
            let mut need: BTreeSet<TermId> = BTreeSet::new();
            let mut stack: Vec<TermId> = p.reads_slots[&t].iter().copied().collect();
            let mut through: BTreeSet<TermId> = BTreeSet::new();
            while let Some(x) = stack.pop() {
                if hosted.contains(&x) && need.insert(x) {
                    stack.extend(p.reads_slots[&x].iter().copied());
                }
                // (a text written where it is read reads what it reads there)
                if displayed.contains(&x) && through.insert(x) {
                    stack.extend(p.reads_slots[&x].iter().copied());
                }
            }
            p.order
                .iter()
                .filter(|x| need.contains(x))
                .map(|x| {
                    let (n, ty, b) = &body_of[x];
                    let b = use_locals(b.clone(), &local_copy);
                    // (a block already is one: not put in another)
                    let one_block = {
                        let v: Vec<proc_macro2::TokenTree> = b.clone().into_iter().collect();
                        matches!(v.as_slice(), [proc_macro2::TokenTree::Group(g)] if g.delimiter() == proc_macro2::Delimiter::Brace)
                    };
                    if one_block {
                        quote!(let #n: #ty = #b;)
                    } else {
                        quote!(let #n: #ty = { #b };)
                    }
                })
                .collect()
        };
        // what each step that only reads is: written where it is read
        let reads: BTreeMap<String, TokenStream> = bodies
            .iter()
            .filter(|b| read_only.contains(&b.0))
            .map(|b| {
                let e = &b.4;
                (b.1.to_string(), quote!((#e)))
            })
            .collect();
        for (t, slot, tr, ty, body) in bodies.clone() {
            if hosted.contains(&t) || !live.contains(&t) || read_only.contains(&t) || displayed.contains(&t) {
                continue;
            }
            let mut pre = prelude(t);
            let body = use_locals(body, &local_copy);
            // (a hosted step the work does not name, read another way, is not worked out)
            let mut i = pre.len();
            while i > 0 {
                i -= 1;
                let n = crate::tidy::own_let_name(&pre[i]);
                let rest: TokenStream = pre[i + 1..].iter().cloned().chain(std::iter::once(body.clone())).collect();
                if n.is_some_and(|n| crate::ident_count(rest, &n) == 0) {
                    pre.remove(i);
                }
            }
            let (lets, e) = (pre, body);
            let lets: Vec<TokenStream> = lets;
            if inline.contains(&t) {
                let whole = quote!(#(#lets)* #e);
                let made = match self.free_step(&whole, &ge.ports) {
                    Some((params, args, body)) if !self.is_copy(&tr) => {
                        self.out.helpers.push(quote! {
                            fn #slot(#(#params),*) -> #ty {
                                #body
                            }
                        });
                        quote!(#slot(#(#args),*))
                    }
                    _ => quote!({ #whole }),
                };
                inline_exprs.insert(slot.to_string(), made);
                continue;
            }
            let vis = if public.contains_key(&t) { quote!(pub) } else { quote!() };
            if public.contains_key(&t) && readers(&t).is_empty() {
                if let Some((el, part, ends)) = self.part_of_given(t, &ge.ports, &cx)? {
                    let part = use_locals(part, &local_copy);
                    lent_parts.insert(t);
                    let el = self.ty(&el);
                    // (the steps the part reads, theirs first: those the step's own work as a
                    // list does not read are needed here too)
                    // (and the hosted steps the part names itself, the ends', with theirs)
                    let mut need: BTreeSet<TermId> = BTreeSet::new();
                    let mut stack: Vec<TermId> = bodies
                        .iter()
                        .filter(|b| hosted.contains(&b.0) && crate::ident_count(part.clone(), &b.1.to_string()) > 0)
                        .map(|b| b.0)
                        .collect();
                    stack.extend(p.reads_slots[&t].iter().copied());
                    while let Some(x) = stack.pop() {
                        if hosted.contains(&x) && need.insert(x) {
                            stack.extend(p.reads_slots[&x].iter().copied());
                        }
                    }
                    let mut lets: Vec<TokenStream> = p
                        .order
                        .iter()
                        .filter(|x| need.contains(x))
                        .map(|x| {
                            let (n, ty, b) = &body_of[x];
                            let b = use_locals(b.clone(), &local_copy);
                            // (as `prelude` writes each)
                            let v: Vec<proc_macro2::TokenTree> = b.clone().into_iter().collect();
                            if matches!(v.as_slice(), [proc_macro2::TokenTree::Group(g)] if g.delimiter() == proc_macro2::Delimiter::Brace) {
                                quote!(let #n: #ty = #b;)
                            } else {
                                quote!(let #n: #ty = { #b };)
                            }
                        })
                        .collect();
                    let mut i = lets.len();
                    while i > 0 {
                        i -= 1;
                        let n = crate::tidy::own_let_name(&lets[i]);
                        let rest: TokenStream = lets[i + 1..].iter().cloned().chain(std::iter::once(part.clone())).collect();
                        if n.is_some_and(|n| crate::ident_count(rest, &n) == 0) {
                            lets.remove(i);
                        }
                    }
                    // (the steps the ends are worked out in, named for what they are)
                    let mut code = quote!(#(#lets)* #part);
                    let bound: BTreeSet<String> = lets.iter().filter_map(crate::tidy::own_let_name).collect();
                    for (end, name) in ends.iter().zip(["start", "end"]) {
                        if let Some(n) = end.and_then(|e| self.names.slot_names.get(&e)).map(|n| n.to_string()) {
                            // (a step named here, not one read where it is kept, `self.s4()`)
                            if bound.contains(&n) && n.starts_with('s') && n[1..].chars().all(|c| c.is_ascii_digit()) {
                                code = crate::rename_ident(code, &n, Some(&format_ident!("{}", name)));
                            }
                        }
                    }
                    methods.push(quote! {
                        #[doc = " A part of a list as it is given, lent (each end cut at the list's end)."]
                        pub fn #slot(&self) -> &[#el] {
                            #code
                        }
                    });
                    continue;
                }
            }
            // one of some known texts, chosen in a few operations: the text itself, a `&'static
            // str` lent at each read (nothing made, no cell)
            if tr == Repr::Str && self.is_static_text(t) && constant_time(self, t, &p) {
                static_steps.insert(t);
                let st = use_locals(self.static_text(t, &cx)?.expect("a known text"), &local_copy);
                let clause = std::mem::take(&mut self.out.clause_lets);
                methods.push(quote! {
                    #vis fn #slot(&self) -> &'static str {
                        #(#lets)*
                        #(#clause)*
                        #st
                    }
                });
                continue;
            }
            // an answer that may need itself: a `Result`, worked out at each read (the
            // template's table, if it keeps one, keeps the answer)
            if asked_roots.contains(&t) {
                let rt = rt.clone();
                methods.push(quote! {
                    #[doc = " `Err` where working it out asks for an answer being worked out: that answer needs itself, and has no value."]
                    #vis fn #slot(&self) -> ::core::result::Result<#ty, #rt::Trap> {
                        #(#lets)*
                        #e
                    }
                });
                continue;
            }
            // how the step is kept is the postlude's choice (`postlude.keeping`,
            // `graphlang.graph`), by the kind of step: worked out at each read, no cell, or
            // a cell (a value Rust lends is kept, to be lent)
            let copy = self.is_copy(&tr);
            let keep = if !copy {
                ge.keeping.lent
            } else if self.is_cheap(t, &p) && constant_time(self, t, &p) {
                ge.keeping.few
            } else {
                ge.keeping.more
            };
            if copy && keep == graph_compiler::Keep::Recomputed {
                methods.push(quote! {
                    #vis fn #slot(&self) -> #ty {
                        #(#lets)*
                        #e
                    }
                });
                continue;
            }
            celled.insert(t);
            fields.push(quote!(#slot: ::core::cell::OnceCell<#ty>));
            cell_names.push(slot.clone());
            inits.push(quote!(#slot: ::core::cell::OnceCell::new()));
            let doc = if public.contains_key(&t) {
                quote!(#[doc = " Worked out on first read, and kept until an input it reads changes."])
            } else {
                quote!()
            };
            // a step that reads only inputs is a `fn` of them (two structs that make it the
            // same way share it: `share_fns`)
            let whole = quote!(#(#lets)* #e);
            let init = match self.free_step(&whole, &ge.ports) {
                Some((params, args, body)) if !self.is_copy(&tr) => {
                    // (one expression no other struct makes is written in the cell, `tidy`)
                    self.in_place_fns.insert(slot.to_string());
                    self.out.helpers.push(quote! {
                        fn #slot(#(#params),*) -> #ty {
                            #body
                        }
                    });
                    quote!(|| #slot(#(#args),*))
                }
                _ => quote!(|| { #whole }),
            };
            methods.push(if self.maps.option_live.contains(&t) {
                let inner = self.ty(&tr);
                quote! {
                    #doc
                    #vis fn #slot(&self) -> ::core::option::Option<&#inner> {
                        self.#slot.get_or_init(#init).as_ref()
                    }
                }
            } else if tr == Repr::Str {
                quote! {
                    #doc
                    #vis fn #slot(&self) -> &str {
                        self.#slot.get_or_init(#init)
                    }
                }
            } else if self.is_copy(&tr) {
                quote! {
                    #doc
                    #vis fn #slot(&self) -> #ty {
                        *self.#slot.get_or_init(#init)
                    }
                }
            } else {
                quote! {
                    #doc
                    #vis fn #slot(&self) -> &#ty {
                        self.#slot.get_or_init(#init)
                    }
                }
            });
        }

        // the outputs: a step's own getter, or one that lends or wraps it
        let mut out_fields = Vec::new();
        let mut out_inits = Vec::new();
        let mut struct_cells: Vec<(Ident, Vec<TermId>)> = Vec::new();
        let mut held: Vec<(String, Ident, Vec<Ident>, BTreeSet<String>)> = Vec::new();
        let mut types: Vec<(String, TokenStream)> = Vec::new();
        for l in &ge.listed {
            let osp = self.src.output(ge.span, &l.name);
            let g = Ident::new(&l.name, osp);
            match &l.shape {
                graph_compiler::Shape::Out(o) => {
                    let o = *o;
                    let r = out_reprs[o].clone();
                    let ty = self.ty(&r);
                    let root = roots[o];
                    let read = if p.slots.contains(&root) {
                        let s = &self.names.slot_names[&root];
                        quote!(self.#s())
                    } else {
                        self.expr(root, &cx, true)?
                    };
                    let copy = self.is_copy(&r);
                    if asked_roots.contains(&root) {
                        // (an answer that may need itself: `Err` where it does)
                        let rt = rt.clone();
                        out_fields.push(quote!(pub #g: #ty));
                        out_inits.push(quote!(#g: self.#g()?));
                        if public.get(&root) == Some(&g) {
                            continue;
                        }
                        methods.push(quote! {
                            #[doc = " `Err` where working it out asks for an answer being worked out: that answer needs itself, and has no value."]
                            pub fn #g(&self) -> ::core::result::Result<#ty, #rt::Trap> { #read }
                        });
                        continue;
                    }
                    if let Some(i) = lent.get(&root) {
                        let x = Ident::new(&ge.ports[*i].name, ge.ports[*i].span);
                        out_fields.push(quote!(pub #g: #ty));
                        out_inits.push(if r == Repr::Str {
                            quote!(#g: self.#g().to_owned())
                        } else {
                            quote!(#g: self.#g().clone())
                        });
                        methods.push(if r == Repr::Str {
                            quote!(pub fn #g(&self) -> &str { &self.inputs.#x })
                        } else {
                            quote!(pub fn #g(&self) -> &#ty { &self.inputs.#x })
                        });
                        continue;
                    }
                    if lent_parts.contains(&root) {
                        out_fields.push(quote!(pub #g: #ty));
                        out_inits.push(quote!(#g: self.#g().to_vec().into()));
                        continue;
                    }
                    if let Some(nt) = &out_nt[o] {
                        out_fields.push(quote!(pub #g: #nt));
                        out_inits.push(quote!(#g: self.#g()));
                        // (said only of what a cell keeps)
                        let doc = if celled.contains(&root) {
                            quote!(#[doc = " Worked out on first read, and kept until an input it reads changes."])
                        } else {
                            quote!()
                        };
                        methods.push(quote! {
                            #doc
                            pub fn #g(&self) -> #nt {
                                #nt(#read)
                            }
                        });
                        continue;
                    }
                    // (round 5) one of some known texts is given out as it is lent, a `&'static
                    // str`: nothing is made of it
                    if static_steps.contains(&root) && public.get(&root) == Some(&g) {
                        out_fields.push(quote!(pub #g: &'static str));
                        out_inits.push(quote!(#g: self.#g()));
                        continue;
                    }
                    out_fields.push(quote!(pub #g: #ty));
                    out_inits.push(match (copy, r == Repr::Str) {
                        (true, _) => quote!(#g: self.#g()),
                        (false, true) => quote!(#g: self.#g().to_owned()),
                        (false, false) => quote!(#g: self.#g().clone()),
                    });
                    if public.get(&root) == Some(&g) {
                        continue;
                    }
                    methods.push(match (copy, r == Repr::Str) {
                        (true, _) => quote! {
                            pub fn #g(&self) -> #ty { #read }
                        },
                        (false, true) if p.slots.contains(&root) => quote! {
                            /// Worked out on first read, and kept until an input it reads changes.
                            pub fn #g(&self) -> &str { #read }
                        },
                        (false, _) if p.slots.contains(&root) => quote! {
                            pub fn #g(&self) -> &#ty { #read }
                        },
                        // (read where it is: an input as it is given)
                        (false, true) => quote! {
                            pub fn #g(&self) -> &str { &#read }
                        },
                        (false, false) => quote! {
                            pub fn #g(&self) -> &#ty { &#read }
                        },
                    });
                }
                graph_compiler::Shape::Struct { .. } => {
                    let mut flags = Vec::new();
                    let changed: Vec<Ident> = ge.outputs.iter().map(|o| format_ident!("{}", o.name)).collect();
                    let (ty, value, copy) =
                        self.struct_out(ge, &l.name, &l.shape, &roots, &out_reprs, &changed, &mut types, &mut flags);
                    // the view's reads (`self.g.speed_amount`) are the steps' getters
                    let value = view_reads_to_getters(value, &self.names.slot_names, &inline_exprs);
                    let mut leaves = Vec::new();
                    whole_leaves(&l.shape, &mut Vec::new(), &mut |o, _| leaves.push(roots[o]));
                    // (round 5) a step the struct holds as a field, read by other work too: read
                    // there off the struct's cell (`self.whole().amount`), worked out once,
                    // when what the struct holds is a few operations on numbers
                    let mut paths: Vec<(TermId, Vec<Ident>)> = Vec::new();
                    whole_leaves(&l.shape, &mut Vec::new(), &mut |o, path| paths.push((roots[o], path.to_vec())));
                    if paths.iter().all(|(t, _)| {
                        p.slots.contains(t) && self.repr(*t).is_ok_and(|r| self.is_copy(&r)) && self.is_cheap(*t, &p)
                    }) {
                        // (the steps the struct is made of, which may not read it back)
                        let mut deps: BTreeSet<String> = BTreeSet::new();
                        let mut stack: Vec<TermId> = paths.iter().map(|x| x.0).collect();
                        let mut seen = BTreeSet::new();
                        while let Some(x) = stack.pop() {
                            if seen.insert(x) {
                                if let Some(n) = self.names.slot_names.get(&x) {
                                    deps.insert(n.to_string());
                                }
                                stack.extend(p.reads_slots[&x].iter().copied());
                            }
                        }
                        for (t, path) in &paths {
                            if public.contains_key(t) {
                                continue;
                            }
                            held.push((self.names.slot_names[t].to_string(), g.clone(), path.clone(), deps.clone()));
                        }
                    }
                    // (a field of the struct, beside the getter of the same name)
                    let cell = g.clone();
                    fields.push(quote!(#cell: ::core::cell::OnceCell<#ty>));
                    cell_names.push(cell.clone());
                    inits.push(quote!(#cell: ::core::cell::OnceCell::new()));
                    out_fields.push(quote!(pub #g: #ty));
                    out_inits.push(if copy { quote!(#g: *self.#g()) } else { quote!(#g: self.#g().clone()) });
                    methods.push(quote! {
                        /// Worked out on first read, and kept until an input it reads changes.
                        pub fn #g(&self) -> &#ty {
                            self.#cell.get_or_init(|| #value)
                        }
                    });
                    struct_cells.push((cell, leaves));
                }
            }
        }
        self.out.types = types;
        // (round 5) the reads of a step a struct output's cell holds, in other work: off the cell
        for (slot, getter, path, deps) in &held {
            for m in methods.iter_mut() {
                // (compared without spaces: inside the compiler, tokens print without them)
                let s: String = m.to_string().chars().filter(|c| !c.is_whitespace()).collect();
                // (not in the struct's own getter, nor a step it is made of)
                if s.contains(&format!("self.{getter}.get_or_init"))
                    || s.contains(&format!("fn{slot}("))
                    || deps.iter().any(|d| s.contains(&format!("fn{d}(")))
                {
                    continue;
                }
                *m = read_held(m.clone(), slot, &quote!(self.#getter() #(.#path)*));
            }
        }
        // the outputs known when compiling: constants, read with getters too
        let mut known_consts = Vec::new();
        for k in self.out.known.clone() {
            let osp = self.src.output(ge.span, &k.name);
            let (f, c, ty, value) = (Ident::new(&k.name, osp), &k.cname, &k.ty, &k.value);
            let doc = format!(" `{}`, known when compiling.", k.name);
            known_consts.push(quote! {
                #[doc = #doc]
                pub const #c: #ty = #value;
            });
            let allow = if k.name.chars().any(|c| c.is_uppercase()) {
                quote!(#[allow(non_snake_case)])
            } else {
                quote!()
            };
            methods.push(quote! {
                #allow
                pub const fn #f(&self) -> #ty {
                    #name::#c
                }
            });
        }

        // what each input reaches: the steps that read it, directly or through others
        let mut reaches: Vec<BTreeSet<TermId>> = vec![BTreeSet::new(); ge.ports.len()];
        for t in &p.order {
            let mut ports: BTreeSet<usize> = p.reads_ports[t].clone();
            for s in &p.reads_slots[t] {
                for (i, r) in reaches.iter().enumerate() {
                    if r.contains(s) {
                        ports.insert(i);
                    }
                }
            }
            for i in ports {
                reaches[i].insert(*t);
            }
        }
        // what an input that changed makes forgotten
        let forget = |g: &Self, i: usize| -> Vec<TokenStream> {
            let mut out: Vec<TokenStream> = p
                .order
                .iter()
                .filter(|t| reaches[i].contains(t))
                .filter(|t| celled.contains(t))
                .map(|t| {
                    let s = &g.names.slot_names[t];
                    quote!(self.#s.take();)
                })
                .collect();
            for (cell, leaves) in &struct_cells {
                if leaves.iter().any(|t| reaches[i].contains(t) || !p.slots.contains(t)) {
                    out.push(quote!(self.#cell.take();));
                }
            }
            out
        };

        // the inputs
        let mut input_fields = Vec::new();
        let mut changes: Vec<(TokenStream, Vec<TokenStream>)> = Vec::new();
        let mut all_copy = true;
        for (i, port) in ge.ports.iter().enumerate() {
            let user = Ident::new(&port.name, port.span);
            let pr = diag(self.cx.repr_of(&port.ty, port.span))?;
            all_copy &= self.is_copy(&pr);
            let given_ty = match self.port_nt.get(&i).or(self.port_alias.get(&i)) {
                Some(id) => quote!(#id),
                None => self.ty(&pr),
            };
            input_fields.push(quote!(pub #user: #given_ty));
            let (a, b) = match self.port_nt.contains_key(&i) {
                true => (quote!(old.#user.0), quote!(self.inputs.#user.0)),
                false => (quote!(old.#user), quote!(self.inputs.#user)),
            };
            let differs = self.differs_tokens(&pr, a, b)?;
            let f = forget(self, i);
            if !f.is_empty() {
                changes.push((differs, f));
            }
        }
        // one test per set of steps to forget
        let mut grouped: Vec<(Vec<TokenStream>, Vec<TokenStream>)> = Vec::new();
        for (d, f) in changes {
            let key: Vec<String> = f.iter().map(|x| x.to_string()).collect();
            match grouped.iter_mut().find(|g| g.1.iter().map(|x| x.to_string()).collect::<Vec<_>>() == key) {
                Some(g) => g.0.push(d),
                None => grouped.push((vec![d], f)),
            }
        }
        let forgets: Vec<TokenStream> = grouped
            .into_iter()
            .map(|(ds, fs)| {
                quote! {
                    if #(#ds)||* {
                        #(#fs)*
                    }
                }
            })
            .collect();

        // the tables of answers its templates keep (`postlude.answers`): a field each, lent
        // to the template's `fn` by a method of the struct, only while that method runs
        let mut tables = false;
        for (tpl, keep) in self.tpls.answered.clone() {
            if matches!(keep, graph_compiler::Answers::Recomputed | graph_compiler::Answers::Folded { .. }) || !self.tpls.tpl_done.contains(&tpl) {
                continue;
            }
            let f = self.tpl_ident(tpl);
            let (table, make, kept) = self.answers_table(tpl, keep)?;
            let (of, given, _) = self.cx.answers[&tpl].clone();
            let asked = crate::asked_of(&of, &self.cx.templates[tpl].name);
            let mut params = Vec::new();
            let mut args = Vec::new();
            for (j, d) in self.cx.templates[tpl].params.clone().iter().enumerate() {
                let r = diag(self.cx.repr_of(d, self.span))?;
                let ty = self.ty(&r);
                let n = format_ident!("{}", given.get(j).cloned().unwrap_or_else(|| format!("p{j}")));
                params.push(quote!(#n: #ty));
                args.push(quote!(#n));
            }
            let rr = diag(self.cx.repr_of(&self.cx.templates[tpl].result.clone(), self.span))?;
            let rty = self.ty(&rr);
            let by = given.iter().map(|g| format!("`{g}`")).collect::<Vec<_>>().join(", ");
            let fdoc = format!(" `{of}`'s answers, by {by}: {kept}.");
            let mdoc = format!(" {asked} at {by}, from the answers it keeps.");
            fields.push(quote!(#[doc = #fdoc] #f: ::core::cell::RefCell<#table>));
            inits.push(quote!(#f: ::core::cell::RefCell::new(#make)));
            methods.push(if self.tpls.asking.contains(&tpl) {
                let rt = rt.clone();
                quote! {
                    #[doc = #mdoc]
                    fn #f(&self, #(#params),*) -> ::core::result::Result<#rty, #rt::Trap> {
                        #f(#(#args,)* &mut self.#f.borrow_mut(), &mut ::std::collections::HashSet::new())
                    }
                }
            } else {
                quote! {
                    #[doc = #mdoc]
                    fn #f(&self, #(#params),*) -> #rty {
                        #f(#(#args,)* &mut self.#f.borrow_mut())
                    }
                }
            });
            tables = true;
        }

        // the struct's conditions, tested in `new` and in `update`
        let nt_names: BTreeSet<String> = self.port_nt.keys().map(|i| ge.ports[*i].name.clone()).collect();
        let mut checks: Vec<TokenStream> = checks.into_iter().map(|t| unwrap_given(t, &nt_names)).collect();
        let sites = self.refusal_sites();
        checks.sort_by_key(|t| refusal_key(t, &sites));
        let errs = self.errors_doc(&checks, None);
        let refusal_items: Vec<TokenStream> = self.refuse.refusals.iter().map(|r| r.1.clone()).collect();
        // `const` when every `fn` the tests call is (`matches!` and operators are)
        let helpers_text: Vec<String> = self.out.helpers.iter().map(|h| h.to_string()).collect();
        let calls_const = |ts: &TokenStream| -> bool {
            let mut ids = BTreeSet::new();
            called_fns(ts.clone(), &mut ids);
            ids.iter().all(|f| {
                // (`Ok`, `Some` and the like build values; a test's own `fn` must be `const`)
                f.starts_with(|c: char| c.is_uppercase())
                    || helpers_text.iter().any(|h| h.contains(&format!("const fn {f} (")))
            })
        };
        let check_const = if checks.iter().all(|c| Self::const_body(c) && calls_const(c)) { quote!(const) } else { quote!() };
        // with no cell to forget, `update` makes the struct anew from the inputs `f` leaves
        // (`new` tests them), and `new` tests the conditions itself: no `check` of its own
        let anew = any_check && cell_names.is_empty() && !tables;
        let (check_fn, new_sig, new_body, update_ret, update_check, update_ok, input_err, new_mode) = if anew {
            (
                quote!(),
                quote!(-> ::core::result::Result<Self, #rt::Refusal>),
                quote! {
                    #(#checks)*
                    Ok(Self { #(#inits,)* })
                },
                quote!(-> ::core::result::Result<(), #rt::Refusal>),
                quote!(),
                quote!(),
                quote!(#rt::Refusal),
                format_ident!("result"),
            )
        } else if any_check {
            (
                quote! {
                    /// The struct's conditions on these inputs.
                    #check_const fn check(inputs: &#inputs_name) -> ::core::result::Result<(), #rt::Refusal> {
                        #(#checks)*
                        Ok(())
                    }
                },
                quote!(-> ::core::result::Result<Self, #rt::Refusal>),
                quote! {
                    if let Err(e) = Self::check(&inputs) {
                        return Err(e);
                    }
                    Ok(Self { #(#inits,)* })
                },
                quote!(-> ::core::result::Result<(), #rt::Refusal>),
                quote! {
                    if let Err(e) = Self::check(&self.inputs) {
                        self.inputs = old;
                        return Err(e);
                    }
                },
                quote!(Ok(())),
                quote!(#rt::Refusal),
                format_ident!("result"),
            )
        } else {
            (
                quote!(),
                quote!(-> Self),
                quote!(Self { #(#inits,)* }),
                quote!(),
                quote!(),
                quote!(),
                quote!(::core::convert::Infallible),
                format_ident!("ok"),
            )
        };
        // (a table is made by a `fn` that is not `const`)
        let new_const = if tables {
            quote!()
        } else if any_check {
            check_const.clone()
        } else {
            quote!(const)
        };
        let new_must = if any_check { quote!() } else { quote!(#[must_use]) };
        let copy_old = if all_copy { quote!(self.inputs) } else { quote!(self.inputs.clone()) };
        // inputs that are not `Clone` (a Rust type of the program's): no copy to compare with,
        // so every cell is forgotten; with conditions to test, no copy to go back to either
        let (inputs_derive, outputs_derive, main_derive) = self.type_derives(ge, &out_reprs, false)?;
        // (a Rust type of the program's is compared with `==` when it is given, as before,
        // and copied to be compared: it is asked to be `Clone` as well)
        let inputs_derive = if inputs_derive.to_string().contains("Clone") {
            inputs_derive
        } else {
            quote!(#[derive(Clone)] #inputs_derive)
        };
        let cloned = true;
        let forgets = if cloned {
            forgets
        } else {
            let all: Vec<TokenStream> = p
                .order
                .iter()
                .filter(|t| celled.contains(t))
                .map(|t| {
                    let s = &self.names.slot_names[t];
                    quote!(self.#s.take();)
                })
                .chain(struct_cells.iter().map(|(c, _)| quote!(self.#c.take();)))
                .collect();
            all
        };
        let keep_old = !forgets.is_empty() && cloned || any_check;
        let take_old = if keep_old { quote!(let old = #copy_old;) } else { quote!() };
        let update_body = if anew {
            quote! {
                let mut next = #copy_old;
                f(&mut next);
                *self = Self::new(next)?;
                Ok(())
            }
        } else {
            quote! {
                #take_old
                f(&mut self.inputs);
                #update_check
                #(#forgets)*
                #update_ok
            }
        };
        let update_doc = if anew {
            quote! {
                /// Changes the inputs at once: `f` changes any of them, and the struct's
                /// conditions are tested on what it leaves; refused, nothing changes.
                ///
                #errs
            }
        } else if any_check {
            quote! {
                /// Changes the inputs at once: `f` changes any of them, the struct's conditions are
                /// tested on what it leaves, and refused, nothing changes. What reads an input
                /// that changed is forgotten, and worked out again when it is read.
                ///
                #errs
            }
        } else {
            quote! {
                /// Changes the inputs at once: `f` changes any of them. What reads an input that
                /// changed is forgotten, and worked out again when it is read.
            }
        };
        // the setters: `update` of one input
        for port in &ge.ports {
            let user = Ident::new(&port.name, port.span);
            let setter = format_ident!("set_{}", port.name, span = port.span);
            let i = ge.ports.iter().position(|q| q.name == port.name).unwrap();
            let pr = diag(self.cx.repr_of(&port.ty, port.span))?;
            // a list or a text as anything that becomes one; a map as it is (README,
            // "Conventions" 5), named as the program names its set
            let (arg, conv) = match self.port_nt.get(&i).or(self.port_alias.get(&i)) {
                Some(id) => (quote!(v: #id), quote!()),
                None if self.is_copy(&pr) || matches!(pr, Repr::HashMap(..)) => {
                    let t = self.ty(&pr);
                    (quote!(v: #t), quote!())
                }
                None => {
                    let t = self.ty(&pr);
                    (quote!(v: impl Into<#t>), quote!(let v = v.into();))
                }
            };
            let doc = format!(" `update(|i| i.{} = v)`.", port.name);
            methods.push(quote! {
                #[doc = #doc]
                pub fn #setter(&mut self, #arg) #update_ret {
                    #conv
                    self.update(|i| i.#user = v)
                }
            });
        }
        self.lazy = false;
        self.hosted_steps.clear();
        let ret_unused = quote!();
        let _ = ret_unused;
        // the derives: as before, the struct with `OnceCell`s is `Clone, Debug`
        let (a_main, a_in, a_out) = (
            naming_allow(&name, &fields),
            naming_allow(&inputs_name, &input_fields),
            naming_allow(&outputs_name, &out_fields),
        );
        let to_outputs_const = quote!();
        // (an output that may need itself makes the outputs a `Result`)
        let (to_outputs_fn, trap_arg) = if asked_roots.is_empty() {
            (
                quote! {
                    /// The outputs by value (each worked out if it is not yet).
                    #[must_use]
                    pub #to_outputs_const fn to_outputs(&self) -> #outputs_name {
                        #outputs_name { #(#out_inits,)* }
                    }
                },
                quote!(),
            )
        } else {
            (
                quote! {
                    /// The outputs by value (each worked out if it is not yet); `Err` where one
                    /// needs itself.
                    pub fn to_outputs(&self) -> ::core::result::Result<#outputs_name, #rt::Trap> {
                        Ok(#outputs_name { #(#out_inits,)* })
                    }
                },
                quote!(, trap #rt::Trap),
            )
        };
        let cells_arg = if cell_names.is_empty() { quote!() } else { quote!(, cells [#(#cell_names),*]) };
        let methods: Vec<TokenStream> = methods.into_iter().map(|m| with_reads(m, &reads)).collect();
        let main_impl = quote! {
            impl #name {
                #(#known_consts)*
                #(#refusal_items)*
                #errs
                #new_must
                pub #new_const fn new(inputs: #inputs_name) #new_sig {
                    #new_body
                }
                #check_fn
                /// The inputs the outputs are worked out from.
                pub const fn inputs(&self) -> &#inputs_name {
                    &self.inputs
                }
                #update_doc
                pub fn update(&mut self, f: impl FnOnce(&mut #inputs_name)) #update_ret {
                    #update_body
                }
                #(#methods)*
                #to_outputs_fn
            }
            #rt::impl_graph!(#name, #inputs_name, #outputs_name, #input_err, #new_mode #trap_arg #cells_arg);
        };
        self.out.helpers.push(main_impl);
        let _ = check_const;
        Ok(Some(quote! {
            #main_derive
            #a_main
            pub struct #name {
                #(#fields,)*
            }
            #inputs_derive
            #a_in
            pub struct #inputs_name {
                #(#input_fields,)*
            }
            #outputs_derive
            #a_out
            pub struct #outputs_name {
                #(#out_fields,)*
            }
        }))
    }
}

impl<'c> Gen<'c> {
    /// The template an output is the answer of, when it is one that marks the givens it
    /// works on (`Templates::asking`), asked at the struct's inputs.
    fn asking_answer(&self, root: TermId) -> Option<usize> {
        let x = match self.cx.terms[root as usize] {
            Term::Cast(x) => x,
            _ => root,
        };
        match &self.cx.terms[x as usize] {
            Term::Call(tpl, args) if self.tpls.asking.contains(tpl) && args.iter().all(|a| matches!(self.cx.terms[*a as usize], Term::Port(_))) => Some(*tpl),
            _ => None,
        }
    }

    /// Whether working a term out asks a template that marks the givens it works on.
    fn reaches_asking(&self, t: TermId) -> bool {
        let mut seen = BTreeSet::new();
        let mut stack = vec![t];
        while let Some(x) = stack.pop() {
            if !seen.insert(x) {
                continue;
            }
            match &self.cx.terms[x as usize] {
                Term::Call(tpl, _) | Term::Each(_, tpl, _) if self.tpls.asking.contains(tpl) => return true,
                _ => {}
            }
            stack.extend(self.cx.terms[x as usize].children());
        }
        false
    }

    /// An output that is the work of a template that asks for its own answers, on what the
    /// struct is given (the struct is the definition, `fib` given its `n`): that template
    /// asked, so the answer is the template's, kept with its others.
    fn roots_as_answers(&mut self, roots: Vec<TermId>) -> Vec<TermId> {
        let tpls: Vec<usize> = self.tpls.answered.keys().copied().collect();
        roots
            .into_iter()
            .map(|root| {
                let x = match self.cx.terms[root as usize] {
                    Term::Cast(x) => x,
                    _ => root,
                };
                // (already the template asked at what the struct is given, as a rule read at
                // a key from Rust is, `fib[n]`: read as the others are)
                if x == root {
                    if let Term::Call(tpl, args) = &self.cx.terms[x as usize] {
                        if tpls.contains(tpl) && args.iter().all(|a| matches!(self.cx.terms[*a as usize], Term::Port(_))) {
                            let d = self.cx.term_desc[root as usize].clone();
                            return self.cx.term(Term::Cast(root), d);
                        }
                    }
                }
                for &tpl in &tpls {
                    let Some(body) = self.cx.templates[tpl].body else { continue };
                    let n = self.cx.templates[tpl].params.len();
                    let mut given: BTreeMap<usize, TermId> = BTreeMap::new();
                    let mut seen = BTreeSet::new();
                    if !same_work(self.cx, tpl, body, x, &mut given, &mut seen) || given.len() != n {
                        continue;
                    }
                    // (the answer is the struct's own: no input it reads is a part of another)
                    if given.values().any(|t| !matches!(self.cx.terms[*t as usize], Term::Port(_))) {
                        continue;
                    }
                    self.tpls.answered.entry(tpl).or_insert(graph_compiler::Answers::Recomputed);
                    let args: Vec<TermId> = given.into_values().collect();
                    let rd = self.cx.templates[tpl].result.clone();
                    let call = self.cx.term(Term::Call(tpl, args), rd);
                    let d = self.cx.term_desc[root as usize].clone();
                    return self.cx.term(Term::Cast(call), d);
                }
                root
            })
            .collect()
    }

    /// The input a value is, as it is given (seen at the same Rust type), if it is one.
    /// A step that is a part of a list input as it is given (`xs[a..b]`, the evaluator's part at
    /// positions chosen as the program runs): the members' repr and the slice of the input,
    /// `&xs.as_slice()[a..b]`.
    fn part_of_given(&mut self, t: TermId, ports: &[Port], cx: &Ctx) -> G<Option<(Repr, TokenStream, [Option<TermId>; 2])>> {
        let mut x = t;
        while let Term::Cast(y) = self.cx.terms[x as usize] {
            x = y;
        }
        let Term::Prim(Op::List(graph_compiler::value::ListOp::Slice), args) = self.cx.terms[x as usize].clone() else { return Ok(None) };
        let mut base = args[0];
        while let Term::Cast(y) = self.cx.terms[base as usize] {
            base = y;
        }
        let Term::Port(i) = self.cx.terms[base as usize] else { return Ok(None) };
        let Some(port) = ports.get(i) else { return Ok(None) };
        let Ok(pr) = self.cx.repr_of(&port.ty, port.span) else { return Ok(None) };
        if !self.default_list_repr(&pr) || self.port_nt.contains_key(&i) {
            return Ok(None);
        }
        let Some(el) = self.list_elem_repr(&pr) else { return Ok(None) };
        let x = Ident::new(&port.name, port.span);
        let f = self.expr(args[1], cx, false)?;
        // a part to the list's end (`xs.rest`, `xs[2..]`): to the end, as Rust writes it
        let mut z_at = args[2];
        while let Term::Cast(y) = self.cx.terms[z_at as usize] {
            z_at = y;
        }
        let to_end = matches!(&self.cx.terms[z_at as usize], Term::Prim(Op::Len, l) if l.len() == 1 && {
            let mut b = l[0];
            while let Term::Cast(y) = self.cx.terms[b as usize] {
                b = y;
            }
            b == base
        });
        if to_end {
            return Ok(Some((el, quote!(&self.inputs.#x.as_slice()[#f as usize..]), [Some(args[1]), None])));
        }
        let z = self.expr(args[2], cx, false)?;
        // the ends' steps: the start, and the end before it is cut at the start (`start.max(end)`)
        let end = match &self.cx.terms[args[2] as usize] {
            Term::Select(_, a, b) if *a == args[1] => Some(*b),
            Term::Select(_, a, b) if *b == args[1] => Some(*a),
            _ => Some(args[2]),
        };
        Ok(Some((el, quote!(&self.inputs.#x.as_slice()[#f as usize..#z as usize]), [Some(args[1]), end])))
    }

    fn input_as_given(&mut self, t: TermId, ports: &[Port]) -> Option<usize> {
        let want = self.repr(t).ok()?;
        let mut x = t;
        loop {
            match self.cx.terms[x as usize] {
                Term::Cast(y) => x = y,
                Term::Port(i) => {
                    let q = ports.get(i)?;
                    let pr = self.cx.repr_of(&q.ty, q.span).ok()?;
                    return (pr == want && !self.port_nt.contains_key(&i)).then_some(i);
                }
                _ => return None,
            }
        }
    }

    /// A step's work as a `fn` of the inputs it reads (`self.inputs.n` read as `n`, a `Copy`
    /// one by value, another by reference): its parameters, the arguments that give them,
    /// and the body; `None` when it reads anything else of the struct.
    fn free_step(&mut self, body: &TokenStream, ports: &[Port]) -> Option<(Vec<TokenStream>, Vec<TokenStream>, TokenStream)> {
        let mut read: BTreeSet<String> = BTreeSet::new();
        let replaced = inputs_as_params(body.clone(), &mut read)?;
        let mut copies: BTreeMap<String, bool> = BTreeMap::new();
        let (mut params, mut args) = (Vec::new(), Vec::new());
        let mut slices: Vec<String> = Vec::new();
        for (i, port) in ports.iter().enumerate() {
            if !read.contains(&port.name) {
                continue;
            }
            let x = Ident::new(&port.name, port.span);
            let pr = self.cx.repr_of(&port.ty, port.span).ok()?;
            let ty = match self.port_nt.get(&i).or(self.port_alias.get(&i)) {
                Some(id) => quote!(#id),
                None => self.ty(&pr),
            };
            let copy = self.is_copy(&pr);
            // a list a store keeps, only walked, counted or looked at as a slice: given as
            // the slice (`&[T]`, as clippy's `ptr_arg` asks of a `&Vec`; README, "Conventions")
            if !copy && !self.port_nt.contains_key(&i) && known_store(self, &pr) {
                let marked = format!("__param_{}", port.name);
                if let (Some(el), true) = (self.list_elem_repr(&pr), slice_reads_only(replaced.clone(), &marked)) {
                    let et = self.ty(&el);
                    copies.insert(port.name.clone(), true);
                    params.push(quote!(#x: &[#et]));
                    args.push(quote!(self.inputs.#x.as_slice()));
                    slices.push(marked);
                    continue;
                }
            }
            copies.insert(port.name.clone(), copy);
            if copy {
                params.push(quote!(#x: #ty));
                args.push(quote!(self.inputs.#x));
            } else {
                params.push(quote!(#x: &#ty));
                args.push(quote!(&self.inputs.#x));
            }
        }
        let replaced = slices.iter().fold(replaced, |ts, m| unslice(ts, m));
        let body = deref_params(replaced, &copies);
        Some((params, args, body))
    }
}

/// Whether a type is one of graph-std's stores of a list (`VecList`, `PoolVec`), whose
/// members are a slice (`as_slice`) and walk themselves as one (`iter`).
pub(crate) fn known_store(g: &mut Gen, r: &Repr) -> bool {
    let Repr::Extern(id) = r else { return false };
    if g.list_elem_repr(r).is_none() {
        return false;
    }
    let p = g.cx.extern_tys[*id].tokens.to_string().replace(' ', "");
    ["graph_std::VecList<", "graph_std::PoolVec<"]
        .iter()
        .any(|k| p.starts_with(k) || p.strip_prefix("::").is_some_and(|q| q.starts_with(k)))
}

/// The methods a slice has as a store of a list has them.
const SLICE_METHODS: &[&str] = &["as_slice", "iter", "len", "is_empty"];

/// Whether every read of the marked parameter is `x.m()` or `(&x).m()` with `m` a method a
/// slice has too (`as_slice` read as the slice itself).
fn slice_reads_only(ts: TokenStream, marked: &str) -> bool {
    use proc_macro2::{Delimiter, TokenTree};
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let is_mark = |t: &TokenTree| matches!(t, TokenTree::Ident(i) if i == marked);
    let method_after = |k: usize| -> bool {
        matches!(v.get(k), Some(TokenTree::Punct(p)) if p.as_char() == '.')
            && matches!(v.get(k + 1), Some(TokenTree::Ident(m)) if SLICE_METHODS.contains(&m.to_string().as_str()))
            && matches!(v.get(k + 2), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis)
    };
    for (k, t) in v.iter().enumerate() {
        match t {
            TokenTree::Ident(_) if is_mark(t) => {
                if !method_after(k + 1) {
                    return false;
                }
            }
            TokenTree::Group(g) => {
                let inner: Vec<TokenTree> = g.stream().into_iter().collect();
                let borrowed = g.delimiter() == Delimiter::Parenthesis && borrow_of(&inner, &is_mark);
                if borrowed {
                    if !method_after(k + 1) {
                        return false;
                    }
                } else if !slice_reads_only(g.stream(), marked) {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

/// `&x` or `&*x` of the marked parameter, in parentheses or not.
fn borrow_of(inner: &[proc_macro2::TokenTree], is_mark: &dyn Fn(&proc_macro2::TokenTree) -> bool) -> bool {
    use proc_macro2::TokenTree;
    match inner {
        // (`((&x))`: the parentheses around it)
        [TokenTree::Group(g)] if g.delimiter() == proc_macro2::Delimiter::Parenthesis => {
            borrow_of(&g.stream().into_iter().collect::<Vec<_>>(), is_mark)
        }
        [TokenTree::Punct(p), m] => p.as_char() == '&' && is_mark(m),
        [TokenTree::Punct(p), TokenTree::Punct(d), m] => p.as_char() == '&' && d.as_char() == '*' && is_mark(m),
        _ => false,
    }
}

/// The marked parameter, now a slice: `x.as_slice()` and `(&x).as_slice()` are `x`.
fn unslice(ts: TokenStream, marked: &str) -> TokenStream {
    use proc_macro2::{Delimiter, Group, TokenTree};
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let is_mark = |t: &TokenTree| matches!(t, TokenTree::Ident(i) if i == marked);
    let borrowed = |t: &TokenTree| match t {
        TokenTree::Group(g) if g.delimiter() == Delimiter::Parenthesis => {
            let inner: Vec<TokenTree> = g.stream().into_iter().collect();
            borrow_of(&inner, &is_mark)
        }
        _ => false,
    };
    let as_slice_at = |k: usize| {
        matches!(v.get(k), Some(TokenTree::Punct(p)) if p.as_char() == '.')
            && matches!(v.get(k + 1), Some(TokenTree::Ident(m)) if m == "as_slice")
            && matches!(v.get(k + 2), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis && g.stream().is_empty())
    };
    let mut out: Vec<TokenTree> = Vec::new();
    let mut k = 0;
    while k < v.len() {
        let t = &v[k];
        if is_mark(t) || borrowed(t) {
            out.push(TokenTree::Ident(format_ident!("{}", marked)));
            k += if as_slice_at(k + 1) { 4 } else { 1 };
            continue;
        }
        match t {
            TokenTree::Group(g) => {
                let mut ng = Group::new(g.delimiter(), unslice(g.stream(), marked));
                ng.set_span(g.span());
                out.push(TokenTree::Group(ng));
            }
            t => out.push(t.clone()),
        }
        k += 1;
    }
    out.into_iter().collect()
}

/// `self.inputs.x` as `x`, noting each; `None` when anything else of `self` is read.
fn inputs_as_params(ts: TokenStream, read: &mut BTreeSet<String>) -> Option<TokenStream> {
    use proc_macro2::{Group, TokenTree};
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let is_dot = |t: Option<&TokenTree>| matches!(t, Some(TokenTree::Punct(p)) if p.as_char() == '.');
    let mut out: Vec<TokenTree> = Vec::new();
    let mut k = 0;
    while k < v.len() {
        match &v[k] {
            TokenTree::Group(g) => {
                let mut ng = Group::new(g.delimiter(), inputs_as_params(g.stream(), read)?);
                ng.set_span(g.span());
                out.push(TokenTree::Group(ng));
                k += 1;
            }
            TokenTree::Ident(i) if i == "self" => {
                let inputs = is_dot(v.get(k + 1))
                    && matches!(v.get(k + 2), Some(TokenTree::Ident(n)) if n == "inputs")
                    && is_dot(v.get(k + 3));
                let Some(TokenTree::Ident(x)) = v.get(k + 4).filter(|_| inputs) else { return None };
                read.insert(x.to_string());
                // (marked, to be read by value or through the reference)
                out.push(TokenTree::Ident(format_ident!("__param_{}", x)));
                k += 5;
            }
            t => {
                out.push(t.clone());
                k += 1;
            }
        }
    }
    Some(out.into_iter().collect())
}

/// The marked parameters as they are passed: a `Copy` one by name, another through its
/// reference (`(*xs)`).
fn deref_params(ts: TokenStream, copies: &BTreeMap<String, bool>) -> TokenStream {
    use proc_macro2::{Group, TokenTree};
    ts.into_iter()
        .flat_map(|t| -> Vec<TokenTree> {
            match t {
                TokenTree::Group(g) => {
                    let mut ng = Group::new(g.delimiter(), deref_params(g.stream(), copies));
                    ng.set_span(g.span());
                    vec![TokenTree::Group(ng)]
                }
                TokenTree::Ident(i) if i.to_string().starts_with("__param_") => {
                    let n = i.to_string()["__param_".len()..].to_string();
                    let x = format_ident!("{}", n);
                    if copies.get(&n).copied().unwrap_or(true) {
                        vec![TokenTree::Ident(x)]
                    } else {
                        quote!((*#x)).into_iter().collect()
                    }
                }
                t => vec![t],
            }
        })
        .collect()
}

/// The view's reads of steps (`self.g.speed_amount`, `self.g.text.clone()`) as the steps'
/// getters (`self.speed_amount()`, `self.text().clone()`).
fn view_reads_to_getters(ts: TokenStream, names: &BTreeMap<TermId, Ident>, inline: &BTreeMap<String, TokenStream>) -> TokenStream {
    use proc_macro2::{Delimiter, Group, Punct, Spacing, TokenTree};
    let known: BTreeSet<String> = names.values().map(|i| i.to_string()).collect();
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let mut out: Vec<TokenTree> = Vec::new();
    let is_dot = |t: Option<&TokenTree>| matches!(t, Some(TokenTree::Punct(p)) if p.as_char() == '.');
    let mut k = 0;
    while k < v.len() {
        match &v[k] {
            TokenTree::Group(g) => {
                let mut ng = Group::new(g.delimiter(), view_reads_to_getters(g.stream(), names, inline));
                ng.set_span(g.span());
                out.push(TokenTree::Group(ng));
                k += 1;
            }
            TokenTree::Ident(i)
                if i == "self"
                    && is_dot(v.get(k + 1))
                    && matches!(v.get(k + 2), Some(TokenTree::Ident(g)) if g == "g")
                    && is_dot(v.get(k + 3))
                    && matches!(v.get(k + 4), Some(TokenTree::Ident(x)) if known.contains(&x.to_string())) =>
            {
                let x = v[k + 4].to_string();
                k += 5;
                if let Some(e) = inline.get(&x) {
                    // worked out here; a `.clone()` of what the view would read is not needed
                    out.extend(e.clone());
                    if is_dot(v.get(k)) && matches!(v.get(k + 1), Some(TokenTree::Ident(c)) if c == "clone") {
                        k += 3;
                    }
                    continue;
                }
                out.push(v[k - 5].clone());
                out.push(TokenTree::Punct(Punct::new('.', Spacing::Alone)));
                out.push(v[k - 1].clone());
                out.push(TokenTree::Group(Group::new(Delimiter::Parenthesis, TokenStream::new())));
            }
            t => {
                out.push(t.clone());
                k += 1;
            }
        }
    }
    out.into_iter().collect()
}

/// The steps something reads: the steps what Rust reads is (an output, a struct output's
/// field, a kept field's next value) or names through no other step, then each step named in
/// the work of one read. The work as written is what counts: a step the program's terms
/// read but the Rust that works it out does not (a map made from the pairs where they are,
/// not from a copy of them) is not read.
fn live_steps(
    g: &Gen,
    ge: &GraphExport,
    roots: &[TermId],
    p: &Plan,
    bodies: &[(TermId, Ident, Repr, TokenStream, TokenStream)],
    lent: &BTreeMap<TermId, usize>,
) -> BTreeSet<TermId> {
    let mut read: Vec<TermId> = Vec::new();
    for l in &ge.listed {
        match &l.shape {
            // (an input lent as it is given reads no step)
            graph_compiler::Shape::Out(o) if lent.contains_key(&roots[*o]) => {}
            graph_compiler::Shape::Out(o) => read.push(roots[*o]),
            shape => whole_leaves(shape, &mut Vec::new(), &mut |o, _| read.push(roots[o])),
        }
    }
    let mut stack: Vec<TermId> = Vec::new();
    let mut seen = BTreeSet::new();
    while let Some(x) = read.pop() {
        if !seen.insert(x) {
            continue;
        }
        if p.slots.contains(&x) {
            stack.push(x);
            continue;
        }
        read.extend(g.cx.terms[x as usize].children());
    }
    let by_name: BTreeMap<String, TermId> = bodies.iter().map(|b| (b.1.to_string(), b.0)).collect();
    let body_of: BTreeMap<TermId, &TokenStream> = bodies.iter().map(|b| (b.0, &b.4)).collect();
    let mut live = BTreeSet::new();
    while let Some(t) = stack.pop() {
        if !live.insert(t) {
            continue;
        }
        let Some(body) = body_of.get(&t) else { continue };
        let mut names = BTreeSet::new();
        token_idents((*body).clone(), &mut names);
        stack.extend(names.iter().filter_map(|n| by_name.get(n)).copied());
    }
    live
}

/// Whether a step's own work (up to the steps it reads) takes a few operations whatever its
/// inputs hold: nothing walked, hashed or made. A list is read in a few operations for its
/// length or one member at a position (`len()`, `first()`, `get(k)`), as a text is for its
/// length (`chars().count()`, as the targets read it) and a choice for its alternative; it
/// is walked when compared whole, and a map is hashed when looked up in. A value that is not
/// flat (a text, a list) made on the way (a member cloned, a list converted) is made, not
/// read.
pub(crate) fn constant_time(g: &mut Gen, t: TermId, p: &Plan) -> bool {
    let mut seen = BTreeSet::new();
    let mut stack = vec![t];
    while let Some(x) = stack.pop() {
        if !seen.insert(x) {
            continue;
        }
        if x != t && p.slots.contains(&x) {
            continue;
        }
        let term = g.cx.terms[x as usize].clone();
        let flat_at = |g: &mut Gen, y: TermId| g.repr(y).is_ok_and(|r| flat(g, &r, 0));
        let ok = match &term {
            // (codegen loop 6) a walk of a list its set keeps short (`[Item; <= 4]`), each
            // member's work a few operations, is a few operations too; nothing is made
            Term::Each(EachKind::Map | EachKind::Filter | EachKind::All, tpl, args)
                if list_len_max(g, args[0]).is_some_and(|n| n <= SHORT_WALK) && !g.tpl_recurses(*tpl) =>
            {
                match g.cx.templates[*tpl].body {
                    Some(b) => {
                        let inside = constant_time(g, b, p);
                        if inside {
                            // (the body is its own work: its terms are not this step's)
                            stack.extend(args.iter().skip(1).copied());
                            stack.push(args[0]);
                            seen.insert(x);
                            continue;
                        }
                        false
                    }
                    None => false,
                }
            }
            Term::Prim(Op::List(ListOp::Sum | ListOp::Contains), a)
                if a.first().is_some_and(|l| list_len_max(g, *l).is_some_and(|n| n <= SHORT_WALK)) =>
            {
                true
            }
            Term::Call(..) | Term::Each(..) | Term::Extern(..) => false,
            Term::Prim(
                Op::List(_)
                | Op::Text(_)
                | Op::Format
                | Op::Push
                | Op::Concat
                | Op::Assoc
                | Op::Keys
                | Op::MapAt
                | Op::Has,
                _,
            ) => false,
            // a comparison of lists or texts walks them, as far as a known one goes
            Term::Prim(Op::Eq | Op::Lt | Op::Le, a) => {
                a.iter().all(|y| flat_at(g, *y)) || a.iter().any(|y| matches!(g.cx.terms[*y as usize], Term::Const(_)))
            }
            Term::Same(a, b) => {
                (flat_at(g, *a) && flat_at(g, *b))
                    || [a, b].iter().any(|y| matches!(g.cx.terms[**y as usize], Term::Const(_)))
            }
            // read where it is: an input, a field of one, a constant
            Term::Port(_) | Term::Param(..) | Term::Const(_) | Term::Field(..) => true,
            // the same value at another type: read in place when it is the same Rust value or
            // an alternative of a choice (a `match` binds it)
            Term::Cast(y) => {
                let (from, to) = (g.repr(*y), g.repr(x));
                match (from, to) {
                    (Ok(a), Ok(b)) => a == b || matches!(a, Repr::Extern(_)) || flat(g, &b, 0),
                    _ => false,
                }
            }
            // (round 5) a choice of known texts made on the way: nothing is made
            Term::Select(..) if g.is_static_text(x) => true,
            // a value made on the way is a few operations when it is flat
            _ => x == t || flat_at(g, x),
        };
        if !ok {
            return false;
        }
        stack.extend(term.children());
    }
    true
}

/// (codegen loop 6) The longest a walk may be and still be a few operations: a cell costs a
/// test and a store, about what eight additions of numbers cost.
pub(crate) const SHORT_WALK: u64 = 8;

/// (codegen loop 6) The most members the list `t` can have, when something bounds it: an
/// input whose set says so (its test `len <= n`), a list of known length, or a walk of such a
/// list (as long as it, or shorter).
pub(crate) fn list_len_max(g: &Gen, t: TermId) -> Option<u64> {
    match &g.cx.terms[t as usize] {
        Term::Cast(y) => list_len_max(g, *y),
        Term::Each(EachKind::Map | EachKind::Filter, _, args) => list_len_max(g, args[0]),
        Term::Port(i) => g.port_len_max.get(i).copied(),
        _ => match &*g.cx.term_desc[t as usize] {
            graph_compiler::value::Desc::VecT(items, None) => Some(items.len() as u64),
            _ => None,
        },
    }
}

/// (codegen loop 6) What a set's test says of the length of its value (parameter 0 of
/// `tpl`): `len <= n` (or `< n`), alone or with other tests that must hold too.
pub(crate) fn test_len_max(g: &Gen, tpl: usize, t: TermId) -> Option<u64> {
    let is_len_of_param = |x: TermId| {
        let mut x = x;
        while let Term::Cast(y) = g.cx.terms[x as usize] {
            x = y;
        }
        matches!(&g.cx.terms[x as usize], Term::Prim(Op::Len, a)
            if matches!(g.cx.terms[a[0] as usize], Term::Param(tp, 0) if tp == tpl))
    };
    let num = |x: TermId| match &g.cx.terms[x as usize] {
        Term::Const(graph_compiler::value::Value::Num(n)) if n.is_integer() => n.to_integer().try_into().ok(),
        _ => None,
    };
    match &g.cx.terms[t as usize] {
        Term::Cast(y) => test_len_max(g, tpl, *y),
        // `a and b`: either one's bound holds
        Term::Select(c, a, b) if g.cx.term_const_bool(*b) == Some(false) => {
            [test_len_max(g, tpl, *c), test_len_max(g, tpl, *a)].into_iter().flatten().min()
        }
        Term::Prim(Op::Le, a) if a.len() == 2 && is_len_of_param(a[0]) => num(a[1]).and_then(|n: i64| u64::try_from(n).ok()),
        Term::Prim(Op::Lt, a) if a.len() == 2 && is_len_of_param(a[0]) => {
            num(a[1]).and_then(|n: i64| u64::try_from(n - 1).ok())
        }
        _ => None,
    }
}

/// Whether a value of this Rust type is copied, compared or matched in a few operations: a
/// number, a Bool, a tag, and anything of fixed size made of them (an `Option` of one, a
/// choice of them, a plain `Copy` struct); not a text, a list, a map or a `BigRational`.
fn flat(g: &mut Gen, r: &Repr, depth: usize) -> bool {
    if depth > 8 {
        return false;
    }
    let inner: Vec<Rc<Desc>> = match r {
        Repr::Int(_) | Repr::Ratio(_) | Repr::F64 | Repr::F32 | Repr::Bool | Repr::Unit(_) => return true,
        Repr::Array(e, _) => return flat(g, e, depth + 1),
        Repr::Tuple(v) => return v.iter().all(|e| flat(g, e, depth + 1)),
        Repr::Str | Repr::BigRatio | Repr::Vector(_) | Repr::Map(..) | Repr::HashMap(..) => return false,
        Repr::Extern(_) if g.is_copy(r) => return true,
        Repr::Extern(_) => match g.info_of_repr(r) {
            Some(InfoKind::Option(inner)) => vec![inner],
            Some(InfoKind::Choice(values, _)) => values.into_iter().map(|(_, d)| d).collect(),
            Some(InfoKind::Known(_)) => return true,
            _ => return false,
        },
    };
    inner.iter().all(|d| {
        let span = g.span;
        g.cx.repr_of(d, span).is_ok_and(|r| flat(g, &r, depth + 1))
    })
}

/// Whether a step is something Rust reads (an output), not only a step other steps read.
fn read_elsewhere_but_steps(_ge: &GraphExport, roots: &[TermId], t: &TermId) -> bool {
    roots.iter().any(|r| r == t)
}

/// Whether a step only reads, or makes one operation of what it reads: a field of an input
/// or of a step, an input seen at another type, a constant, a list's length (`xs.len()`).
/// Such a step is written where it is read, as a person writes `p.x`.
fn reads_only(g: &Gen, t: TermId, p: &Plan) -> bool {
    let mut ops = 0;
    let mut stack = vec![t];
    while let Some(x) = stack.pop() {
        if x != t && p.slots.contains(&x) {
            continue;
        }
        match &g.cx.terms[x as usize] {
            Term::Field(..) | Term::Cast(_) => stack.extend(g.cx.terms[x as usize].children()),
            Term::Port(_) | Term::Param(..) | Term::Const(_) => {}
            Term::Prim(Op::Len, a) => {
                ops += 1;
                stack.extend(a.iter().copied());
            }
            _ => return false,
        }
    }
    ops <= 1 && !matches!(g.cx.terms[t as usize], Term::Port(_) | Term::Const(_) | Term::Param(..))
}

/// The reads of steps that only read (`self.s72()`) as what they read, until none is left.
fn with_reads(ts: TokenStream, reads: &BTreeMap<String, TokenStream>) -> TokenStream {
    use proc_macro2::{Delimiter, Group, TokenTree};
    if reads.is_empty() {
        return ts;
    }
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let mut out: Vec<TokenTree> = Vec::new();
    let is_dot = |t: Option<&TokenTree>| matches!(t, Some(TokenTree::Punct(p)) if p.as_char() == '.');
    let mut k = 0;
    while k < v.len() {
        match &v[k] {
            TokenTree::Ident(i)
                if i == "self"
                    && is_dot(v.get(k + 1))
                    && matches!(v.get(k + 2), Some(TokenTree::Ident(x)) if reads.contains_key(&x.to_string()))
                    && matches!(v.get(k + 3), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis && g.stream().is_empty()) =>
            {
                let TokenTree::Ident(x) = &v[k + 2] else { unreachable!() };
                // (what it reads may be another such step)
                out.extend(with_reads(reads[&x.to_string()].clone(), reads));
                k += 4;
            }
            TokenTree::Group(g) => {
                let mut ng = Group::new(g.delimiter(), with_reads(g.stream(), reads));
                ng.set_span(g.span());
                out.push(TokenTree::Group(ng));
                k += 1;
            }
            t => {
                out.push(t.clone());
                k += 1;
            }
        }
    }
    out.into_iter().collect()
}

/// The reads of hosted steps (`self.db()`) as their locals (`db`, or `(&db)` for one lent).
fn use_locals(ts: TokenStream, locals: &BTreeMap<String, bool>) -> TokenStream {
    use proc_macro2::{Delimiter, Group, TokenTree};
    if locals.is_empty() {
        return ts;
    }
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let mut out: Vec<TokenTree> = Vec::new();
    let is_dot = |t: Option<&TokenTree>| matches!(t, Some(TokenTree::Punct(p)) if p.as_char() == '.');
    let mut k = 0;
    while k < v.len() {
        match &v[k] {
            TokenTree::Group(g) => {
                let mut ng = Group::new(g.delimiter(), use_locals(g.stream(), locals));
                ng.set_span(g.span());
                out.push(TokenTree::Group(ng));
                k += 1;
            }
            TokenTree::Ident(i)
                if i == "self"
                    && is_dot(v.get(k + 1))
                    && matches!(v.get(k + 2), Some(TokenTree::Ident(x)) if locals.contains_key(&x.to_string()))
                    && matches!(v.get(k + 3), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis && g.stream().is_empty()) =>
            {
                let TokenTree::Ident(x) = &v[k + 2] else { unreachable!() };
                if locals[&x.to_string()] {
                    out.push(v[k + 2].clone());
                } else {
                    out.extend(quote!((&#x)));
                }
                k += 4;
            }
            t => {
                out.push(t.clone());
                k += 1;
            }
        }
    }
    out.into_iter().collect()
}

/// The `fn`s these tokens call by a plain name (`int8(…)`), not methods or macros.
fn called_fns(ts: TokenStream, out: &mut BTreeSet<String>) {
    use proc_macro2::{Delimiter, TokenTree};
    let v: Vec<TokenTree> = ts.into_iter().collect();
    for (k, t) in v.iter().enumerate() {
        match t {
            TokenTree::Group(g) => called_fns(g.stream(), out),
            TokenTree::Ident(i) => {
                let call = matches!(v.get(k + 1), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Parenthesis);
                let method = k > 0 && matches!(&v[k - 1], TokenTree::Punct(p) if p.as_char() == '.' || p.as_char() == ':');
                if call && !method {
                    out.insert(i.to_string());
                }
            }
            _ => {}
        }
    }
}

/// (round 5) `work` with its one read of the step `slot` (`self.slot()`) replaced by the
/// step's `value` (lent, as the getter lends it, when it is not `Copy`): `None` when it is
/// read more than once.
fn read_in_place(work: &TokenStream, slot: &str, copy: bool, value: &TokenStream) -> Option<TokenStream> {
    use proc_macro2::{Delimiter, TokenTree as T};
    fn count(ts: &TokenStream, slot: &str, copy: bool, lent_only: &mut bool) -> usize {
        let v: Vec<T> = ts.clone().into_iter().collect();
        let mut n = 0;
        for i in 0..v.len() {
            if let T::Group(g) = &v[i] {
                n += count(&g.stream(), slot, copy, lent_only);
            }
            if is_read(&v, i, slot) {
                n += 1;
                let lent = i > 0 && matches!(&v[i - 1], T::Punct(p) if p.as_char() == '&');
                if !copy && !lent {
                    *lent_only = false;
                }
            }
        }
        n
    }
    fn is_read(v: &[T], i: usize, slot: &str) -> bool {
        matches!(
            (v.get(i), v.get(i + 1), v.get(i + 2), v.get(i + 3)),
            (Some(T::Ident(s)), Some(T::Punct(d)), Some(T::Ident(f)), Some(T::Group(g)))
                if s == "self" && d.as_char() == '.' && f == slot
                    && g.delimiter() == Delimiter::Parenthesis && g.stream().is_empty()
        )
    }
    fn replace(ts: TokenStream, slot: &str, value: &TokenStream) -> TokenStream {
        let v: Vec<T> = ts.into_iter().collect();
        let mut out = TokenStream::new();
        let mut i = 0;
        while i < v.len() {
            if is_read(&v, i, slot) {
                out.extend(std::iter::once(T::Group(proc_macro2::Group::new(Delimiter::Parenthesis, value.clone()))));
                i += 4;
                continue;
            }
            match &v[i] {
                T::Group(g) => {
                    let mut ng = proc_macro2::Group::new(g.delimiter(), replace(g.stream(), slot, value));
                    ng.set_span(g.span());
                    out.extend(std::iter::once(T::Group(ng)));
                }
                t => out.extend(std::iter::once(t.clone())),
            }
            i += 1;
        }
        out
    }
    let mut lent_only = true;
    if count(work, slot, copy, &mut lent_only) != 1 {
        return None;
    }
    Some(replace(work.clone(), slot, value))
}

/// (round 5) `ts` with each read of the step `slot` (`self.slot()`) read as `with`.
fn read_held(ts: TokenStream, slot: &str, with: &TokenStream) -> TokenStream {
    use proc_macro2::{Delimiter, TokenTree as T};
    let v: Vec<T> = ts.into_iter().collect();
    let mut out = TokenStream::new();
    let mut i = 0;
    while i < v.len() {
        let read = matches!(
            (v.get(i), v.get(i + 1), v.get(i + 2), v.get(i + 3)),
            (Some(T::Ident(s)), Some(T::Punct(d)), Some(T::Ident(f)), Some(T::Group(g)))
                if s == "self" && d.as_char() == '.' && f == slot
                    && g.delimiter() == Delimiter::Parenthesis && g.stream().is_empty()
        );
        if read {
            out.extend(std::iter::once(T::Group(proc_macro2::Group::new(Delimiter::Parenthesis, with.clone()))));
            i += 4;
            continue;
        }
        match &v[i] {
            T::Group(g) => {
                let mut ng = proc_macro2::Group::new(g.delimiter(), read_held(g.stream(), slot, with));
                ng.set_span(g.span());
                out.extend(std::iter::once(T::Group(ng)));
            }
            t => out.extend(std::iter::once(t.clone())),
        }
        i += 1;
    }
    out
}

/// Whether `r` is the work `b` of template `tpl` (its body, or a part of it), with each of its
/// parameters some term of `r`'s (`given`, by the parameter's position): the same terms,
/// those parameters aside.
fn same_work(
    cx: &graph_compiler::Cx,
    tpl: usize,
    b: TermId,
    r: TermId,
    given: &mut BTreeMap<usize, TermId>,
    seen: &mut BTreeSet<(TermId, TermId)>,
) -> bool {
    if !seen.insert((b, r)) {
        return true;
    }
    let (tb, tr) = (&cx.terms[b as usize], &cx.terms[r as usize]);
    if let Term::Param(p, i) = tb {
        if *p == tpl {
            return *given.entry(*i).or_insert(r) == r;
        }
    }
    if b == r {
        return true;
    }
    let (kb, kr) = (tb.children(), tr.children());
    if kb.len() != kr.len() || tb.with_children(&kr) != *tr {
        return false;
    }
    kb.into_iter().zip(kr).all(|(x, y)| same_work(cx, tpl, x, y, given, seen))
}
