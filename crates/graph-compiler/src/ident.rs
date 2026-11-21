//! The identity of a function is its definition.
//!
//! Two functions are the same function when they have the same canonical text (positions
//! left out, their own inputs numbered) and refer to the same things. What a function
//! refers to is found in its scope: a value there is compared as a value; a statement
//! there is compared by its own definition, in the same way, without being evaluated, so
//! identity never depends on what happened to be computed first.
//!
//! Keys are built once, on first comparison, and kept on the closure or the statement.

use crate::cx::Cx;
use crate::value::*;
use graph_syntax::{canon_arms, canon_expr, HOLE_PREFIX};
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::rc::Rc;

pub struct DefKey {
    /// Canonical text: `$i` is the definition's own input `i`, `@k` is `caps[k]`.
    pub text: String,
    pub caps: Vec<Cap>,
}

pub enum Cap {
    /// A value of the scope: an input of an enclosing function, a prelude function, a tag.
    Val(AV),
    /// A statement of an enclosing scope, by its definition; and which of its names.
    Stmt(Rc<DefKey>, Option<usize>),
}

impl Cap {
    fn cmp(&self, o: &Cap) -> Ordering {
        match (self, o) {
            (Cap::Val(a), Cap::Val(b)) => av_cmp(a, b),
            (Cap::Stmt(a, i), Cap::Stmt(b, j)) => key_cmp(a, b).then_with(|| i.cmp(j)),
            (Cap::Val(_), Cap::Stmt(..)) => Ordering::Less,
            (Cap::Stmt(..), Cap::Val(_)) => Ordering::Greater,
        }
    }
}

pub fn key_cmp(a: &Rc<DefKey>, b: &Rc<DefKey>) -> Ordering {
    if Rc::ptr_eq(a, b) {
        return Ordering::Equal;
    }
    a.text.cmp(&b.text).then_with(|| a.caps.len().cmp(&b.caps.len())).then_with(|| {
        for (x, y) in a.caps.iter().zip(&b.caps) {
            let c = x.cmp(y);
            if c != Ordering::Equal {
                return c;
            }
        }
        Ordering::Equal
    })
}

thread_local! {
    /// Statements whose keys are being built, outermost first.
    static BUILDING: RefCell<Vec<*const LazyStmt>> = const { RefCell::new(Vec::new()) };
    /// The outermost of them that a cycle has reached.
    static REACHED: Cell<usize> = const { Cell::new(usize::MAX) };
}

fn field(v: &AV, name: &str) -> AV {
    let k = Value::kw(name);
    match v {
        AV::Known(Value::Map(m)) => m.get(&k).cloned().map(AV::Known),
        AV::PMap(pm) => pm.entries.get(&k).cloned(),
        _ => None,
    }
    .unwrap_or_else(|| v.clone())
}

/// What a name refers to in a scope, if anything there binds it.
fn resolve(name: &str, env: &Env) -> Option<Cap> {
    let mut scope = Some(env.clone());
    while let Some(s) = scope {
        let slot = s.vars.borrow().get(name).cloned();
        match slot {
            Some(Slot::Val(av)) => return Some(Cap::Val(av)),
            Some(Slot::Lazy(l, idx)) => return Some(Cap::Stmt(stmt_key(&l, &s), idx)),
            None => {}
        }
        if let ScopeKind::Opened(v) = &s.kind {
            if Cx::has_static_key(v, name) {
                return Some(Cap::Val(field(v, name)));
            }
        }
        scope = s.parent.clone();
    }
    None
}

/// The canonical text of a body and what it refers to. `params` are numbered; every
/// other name that the scope binds is replaced by its place among the things referred
/// to; a name bound inside the body (nothing is ever shadowed) stays as written.
fn build(params: &[Param], env: &Env, body: &dyn Fn(&mut dyn FnMut(&str) -> String, &mut String)) -> DefKey {
    let mut caps: Vec<Cap> = Vec::new();
    let mut seen: Vec<(String, String)> = Vec::new();
    let mut holes = 0;
    let mut text = String::new();
    let mut name = |n: &str| -> String {
        if let Some(r) = seen.iter().find(|s| s.0 == n) {
            return r.1.clone();
        }
        let shown = if let Some(i) = params.iter().position(|p| p.name == n) {
            format!("${i}")
        } else if n.starts_with(HOLE_PREFIX) {
            holes += 1;
            format!("$h{holes}")
        } else if let Some(c) = resolve(n, env) {
            caps.push(c);
            format!("@{}", caps.len() - 1)
        } else {
            n.to_string()
        };
        seen.push((n.to_string(), shown.clone()));
        shown
    };
    body(&mut name, &mut text);
    DefKey { text, caps }
}

fn def_body(def: &FnDef) -> impl Fn(&mut dyn FnMut(&str) -> String, &mut String) + '_ {
    move |name, out| match &def.kind {
        FnKind::Pipeline { head, steps } => {
            canon_expr(head, name, out);
            for s in steps {
                out.push_str(" -> ");
                canon_expr(s, name, out);
            }
        }
        FnKind::Cases(arms) => canon_arms(arms, name, out),
    }
}

pub fn closure_key(c: &Closure) -> Rc<DefKey> {
    c.key.get_or_init(|| Rc::new(build(&c.def.params, &c.env, &def_body(&c.def)))).clone()
}

/// The key of a statement declared in `scope`. A statement that refers to itself, alone
/// or through others, is marked at the point of return by how far back it reaches, so
/// the key does not depend on names.
pub fn stmt_key(l: &Rc<LazyStmt>, scope: &Env) -> Rc<DefKey> {
    if let Some(k) = l.key.get() {
        return k.clone();
    }
    let me = Rc::as_ptr(l);
    let at = BUILDING.with(|b| b.borrow().iter().position(|p| *p == me));
    let depth = BUILDING.with(|b| b.borrow().len());
    if let Some(j) = at {
        REACHED.with(|r| r.set(r.get().min(j)));
        return Rc::new(DefKey { text: format!("<itself, {} out>", depth - j), caps: vec![] });
    }
    BUILDING.with(|b| b.borrow_mut().push(me));
    let def = l.fn_def.borrow().clone();
    let key = Rc::new(match &def {
        Some(def) => build(&def.params, scope, &def_body(def)),
        None => build(&[], scope, &|name, out| {
            for o in &l.stmt.operands {
                canon_expr(o, name, out);
                out.push_str(" -> ");
            }
        }),
    });
    BUILDING.with(|b| b.borrow_mut().pop());
    // a key that reaches a statement still being built is that statement's business
    let reached = REACHED.with(|r| r.get());
    if reached >= depth {
        REACHED.with(|r| r.set(usize::MAX));
        let _ = l.key.set(key.clone());
    }
    key
}
