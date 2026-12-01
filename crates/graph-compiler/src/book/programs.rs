//! `SyntaxFile`'s `program` (DESIGN_TYPES §6): the program a file's text, as data, means.
//!
//! A `SyntaxFile` holds a file's statements as values of the prelude's syntax forms. Its
//! `program` is `(program_of: { path, statements }).value`, the one piece only the compiler
//! provides here: the statements are read back as the parser's tree, each node at the place
//! the data says (`graph_syntax::book::data::program_of`), and worked out as `include "f.graph"
//! as m` works out a file: one struct of the file's statements, in a scope of its own that sees
//! the library and nothing of the program that reads it. It is worked out once for the same
//! data (two files with the same statements mean one program).
//!
//! Not built: a file whose statements `include` another file or name a Rust item (`extern`),
//! and statements that arrive while the program runs (that would link the evaluator into the
//! program: pay for what you use). Statements that are a set, not one value, mean a set of
//! programs, which is kept as `_`.

use super::eval::{err, unsupported, Ev, R};
use super::val::*;
use crate::value::Value;
use graph_syntax::book as ast;
use graph_syntax::book::data::{self, Data, Holds};
use proc_macro2::Span;
use std::collections::HashMap;
use std::rc::Rc;

/// The prelude's definitions of the syntax forms are its names spelt `Syntax` and the form
/// (`SyntaxOp` for the converter's `Op`).
const DEFINED_AS: &str = "Syntax";

/// What the evaluator keeps of the programs it has worked out from data.
#[derive(Default)]
pub struct Programs {
    /// Each form's id (and each tag of the syntax forms), by the tag's number: the form's name.
    kinds: Option<HashMap<usize, &'static str>>,
    /// Each program worked out, by the statements it was worked out from.
    done: HashMap<Data, V>,
    /// The trees the programs were read into: kept as long as the evaluator, which keeps
    /// addresses into them.
    trees: Vec<Rc<ast::Expr>>,
}

impl Ev {
    /// The syntax forms by the number of their id, and their tags by theirs.
    fn syntax_kinds(&mut self, span: Span) -> R<HashMap<usize, &'static str>> {
        if let Some(k) = &self.programs.kinds {
            return Ok(k.clone());
        }
        let mut out = HashMap::new();
        for (form, _) in data::FORMS {
            let Some(i) = self.lib_by_name.get(&format!("{DEFINED_AS}{form}")).copied() else {
                return err("E-NAME", span, format!("the library has no `{DEFINED_AS}{form}`"));
            };
            let def = self.name_value(i)?;
            let id = self.get_field(def, "id", span)?;
            let V::Val(Value::Tag(t, None)) = id else {
                return err("E-NEVER", span, format!("`{DEFINED_AS}{form}.id` is no id"));
            };
            out.insert(t.id, *form);
        }
        for tag in data::TAGS {
            if let Some(Value::Tag(t, None)) = self.library_tag(&format!("{DEFINED_AS}{tag}")) {
                out.insert(t.id, *tag);
            }
        }
        self.programs.kinds = Some(out.clone());
        Ok(out)
    }

    /// A value of a syntax form as data: `None` when it is not one value (a set, or a value that
    /// arrives while the program runs).
    fn syntax_data(&mut self, v: V, holds: Holds, kinds: &HashMap<usize, &'static str>, span: Span) -> R<Option<Data>> {
        let v = self.need(v, span)?;
        let num = |ev: &mut Ev, v: V| -> R<Option<u32>> {
            let v = ev.need(v, span)?;
            Ok(match v {
                V::Val(Value::Num(r)) if r.is_integer() => num_traits::ToPrimitive::to_u32(&r.to_integer()),
                _ => None,
            })
        };
        match holds {
            Holds::Pos => {
                let (l, c) = (self.get_field(v.clone(), "line", span)?, self.get_field(v, "col", span)?);
                let (Some(line), Some(col)) = (num(self, l)?, num(self, c)?) else { return Ok(None) };
                return Ok(Some(Data::Pos(data::Pos { line, col })));
            }
            Holds::Place => {
                let (lo, hi) = (self.get_field(v.clone(), "lo", span)?, self.get_field(v, "hi", span)?);
                let (Some(Data::Pos(lo)), Some(Data::Pos(hi))) =
                    (self.syntax_data(lo, Holds::Pos, kinds, span)?, self.syntax_data(hi, Holds::Pos, kinds, span)?)
                else {
                    return Ok(None);
                };
                return Ok(Some(Data::Place(lo, hi)));
            }
            Holds::Value => {}
        }
        if let Some(b) = v.bool_val() {
            return Ok(Some(Data::Bool(b)));
        }
        Ok(Some(match &v {
            V::Val(Value::Str(s)) => Data::Text(s.to_string()),
            V::Val(Value::Num(_)) => match num(self, v.clone())? {
                Some(n) => Data::Count(n),
                None => return Ok(None),
            },
            V::Val(Value::Tag(t, None)) => {
                if self.library_tag("None").is_some_and(|n| matches!(&n, Value::Tag(u, _) if u.id == t.id)) {
                    Data::None
                } else {
                    match kinds.get(&t.id) {
                        Some(tag) if data::TAGS.contains(tag) => Data::Node(tag, vec![]),
                        _ => return Ok(None),
                    }
                }
            }
            V::Struct(_) => {
                let id = self.get_field(v.clone(), "id", span)?;
                let id = self.need(id, span)?;
                let V::Val(Value::Tag(t, None)) = id else { return Ok(None) };
                let Some(form) = kinds.get(&t.id).copied() else { return Ok(None) };
                let Some(fields) = data::form_fields(form) else { return Ok(None) };
                let mut out = Vec::with_capacity(fields.len());
                for (f, h) in fields {
                    let x = self.get_field(v.clone(), f, span)?;
                    let Some(d) = self.syntax_data(x, *h, kinds, span)? else { return Ok(None) };
                    out.push((*f, d));
                }
                Data::Node(form, out)
            }
            V::List(_) | V::Gen(..) => {
                let Some(items) = self.list_items(&v, span)? else { return Ok(None) };
                let mut out = Vec::with_capacity(items.len());
                for x in items {
                    let Some(d) = self.syntax_data(x, Holds::Value, kinds, span)? else { return Ok(None) };
                    out.push(d);
                }
                Data::List(out)
            }
            _ => return Ok(None),
        }))
    }

    /// `program_of`'s `value`: the program the statements of `sv` (a file's, as data) mean.
    pub(crate) fn program_of(&mut self, sv: &Rc<StructV>, span: Span) -> R<V> {
        let statements = self.field(sv, "statements", span)?;
        let kinds = self.syntax_kinds(span)?;
        let Some(statements) = self.syntax_data(statements, Holds::Value, &kinds, span)? else {
            // statements that are a set mean a set of programs
            return Ok(V::Any);
        };
        if let Some(v) = self.programs.done.get(&statements) {
            return Ok(v.clone());
        }
        let items = data::program_of(&statements)
            .map_err(|why| super::Error::new("E-NEVER", span, format!("these statements mean no program: {why}")))?;
        let mut entries = Vec::new();
        for it in items {
            match it {
                ast::Item::Statement(s) => entries.push(ast::Entry::Statement(s)),
                ast::Item::Include(i) => {
                    return unsupported(i.span, "the `program` of a file that includes another (`include`)")
                }
                ast::Item::ExternType(_) | ast::Item::ExternRustFn(_) => {
                    return unsupported(span, "the `program` of a file that names a Rust item (`extern`)")
                }
                ast::Item::Scope(_) => unreachable!("data never holds a scope"),
            }
        }
        let place = entries
            .iter()
            .find_map(|e| match e {
                ast::Entry::Statement(s) => Some(s.span),
                _ => None,
            })
            .unwrap_or(span);
        let tree = Rc::new(ast::Expr { kind: ast::ExprKind::Struct { entries }, span: place });
        self.programs.trees.push(tree.clone());
        // a scope of its own, as an included file has: it sees the library, and nothing of
        // the program that reads it
        let k = self.scope_names.len();
        self.scope_names.push(HashMap::new());
        self.scope_uses.push(vec![]);
        self.scope_seen.push(HashMap::new());
        while self.scope_modules.len() <= k {
            self.scope_modules.push(None);
        }
        while self.scope_texts.len() <= k {
            self.scope_texts.push(None);
        }
        self.scope_envs.push(Rc::new(EnvNode { frame: Frame::Scope(k), parent: None }));
        let env = self.scope_envs[k].clone();
        let v = self.eval(&tree, &env)?;
        self.programs.done.insert(statements, v.clone());
        Ok(v)
    }
}
