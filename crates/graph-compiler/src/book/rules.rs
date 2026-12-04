//! Rules: `name[k: S]: T`, the member at any key in a set that is not walked (book, "Rules"
//! and "Members at a key"; OPEN_QUESTIONS 139).
//!
//! `name[k: S]: T` with `S` a set of texts that cannot be listed (`Str`, a regex
//! `r"…"`, either narrowed: `Str: != "x"`) or any other set that is not walked (numbers,
//! `Money`, `_`: `keys_of_a_rule`) writes no field. It says what the member at any key in `S`
//! is: `T`, worked out with `k` standing for the key. So
//!
//! - `:` narrows the fields that are there (`Deep: { a: 6, b: { c: 7 } }`), and an empty
//!   one is reported with the rule that emptied it;
//! - `is` and `match` test the fields that are there (`sets.rs`, `fits_rules`);
//! - a name nobody gave, read under a rule, is what the rule says such a field is, the
//!   whole set; a rule that says `never` says there is no such field (the prelude's `Closed`);
//! - `x[key]` with any key in `S` is `T` with `k` standing for `key` (`member_by_rules`):
//!   `double[4]`, `a.plus[b]`, `fib[30]`. Two rules about a key meet; a key no rule is
//!   about gives `None`; a set of keys gives the set of the members; each member at a key
//!   that is one value is kept in the struct's memo, so a rule that reads its own members
//!   works each out once.
//!
//! The rule is kept as a piece of the struct (`Piece::Rule`): nothing is walked.

use super::eval::{err, unsupported, Ev, R};
use super::val::*;
use crate::value::Value;
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::rc::Rc;

impl Ev {
    /// `name[k for p in s]: v` where `s` is a set that is not walked (`keys_of_a_rule`): the
    /// rule it says, as a struct with no field written. `None` when `s` is something a `for`
    /// walks.
    pub(crate) fn struct_rule(&mut self, f: &ast::For, env: &Env, span: Span) -> R<Option<V>> {
        let ast::Clause { list, pattern, .. } = &f.clauses[0];
        let src = self.eval(list, env)?;
        let src = match src {
            V::Lazy(i) => self.resolve_lazy(i)?.unwrap_or(V::Lazy(i)),
            other => other,
        };
        // a set of lists the program names or writes (`for xs in Numbers`, `for xs in [Int;
        // _]`) is the keys of a rule over lists; a field of the struct around holding one is a
        // list given later, walked as one (OPEN_QUESTIONS 148)
        let lists = matches!(src, V::ListSet(_))
            && f.clauses.len() == 1
            && !f.clauses[0].fields
            && matches!(pattern.kind, ast::PatternKind::Name(_))
            && !self.read_from_around(list, env);
        if !lists && !names_that_cannot_be_listed(&src) && !(f.clauses.len() == 1 && self.keys_of_a_rule(&src, &f.clauses[0])?) {
            return Ok(None);
        }
        let say = "a walk over a set that is not walked gives no member: a rule says what the \
                   member at any key in the set is, written `name[k: S]: T`";
        if f.clauses.len() > 1 {
            return err("E-RULE", span, format!("{say}, with one `in` part"));
        }
        let ast::PatternKind::Name(k) = &pattern.kind else {
            return err("E-RULE", pattern.span, format!("{say}: `k` is a name"));
        };
        let ast::ExprKind::List { items, rest: None } = &f.body.kind else {
            return err("E-RULE", f.body.span, format!("{say}: the key the name walked"));
        };
        let first_is_k = items.len() == 2
            && matches!(&items[0].kind, ast::ExprKind::Name(n) if n.name == k.name);
        if !first_is_k {
            return err(
                "E-RULE",
                f.body.span,
                format!("{say}: the key is the name walked, `name[{}: S]: T`", k.name),
            );
        }
        // the definition the rule is written in, for errors: the statement whose right
        // side holds it
        let inside = |outer: Span| {
            let (a, b) = (outer.start(), outer.end());
            let (x, y) = (span.start(), span.end());
            (a.line, a.column) <= (x.line, x.column) && (y.line, y.column) <= (b.line, b.column)
        };
        let owner = self
            .defs
            .iter()
            .find(|d| {
                d.sources.iter().any(|s| match s {
                    super::eval::Source::Stmt(st) => inside(st.right.span),
                    _ => false,
                })
            })
            .map(|d| d.name.clone());
        let rule = Rc::new(RuleV {
            names: src,
            key: AstRef(pattern as *const ast::Pattern),
            name: k.name.to_string(),
            value: AstRef(&items[1] as *const ast::Expr),
            env: env.clone(),
            fields: false,
            span,
            owner,
            whole: None,
            kept: Default::default(),
            kept_structs: Default::default(),
            keys_of_names: Default::default(),
            fold: Default::default(),
            key_reads_braces: false,
            provided: Default::default(),
            key_layout: Default::default(),
            as_use: Default::default(),
        });
        Ok(Some(V::Struct(StructV::new(
            vec![Piece::Rule(rule)],
            None,
            &self.made,
        ))))
    }

    /// The rule `name[key]: value` (`rule`, kept in braces as `ast::Entry::Rule`), worked out in `env`, the scope
    /// around the braces: its keys the set its key pattern fits. `whole` is the scope of the
    /// braces, when the rule is written beside fields or in a definition that names its value:
    /// what it says is then worked out with the braces' names meaning the struct read.
    pub(crate) fn rule_of(&mut self, rule: &ast::Rule, env: &Env, whole: Option<Rc<Group>>) -> R<Rc<RuleV>> {
        // a key that reads a name of the braces it is written in (`self[i: Nat: < len]`, the
        // library's `List`) is a set for each struct the braces make: the rule is about any key
        // here, and each key is taken apart where the struct is (`rule_at`)
        let reads_braces = |_: &mut Self| -> bool {
            let Some(g) = &whole else { return false };
            let mut names = Vec::new();
            rule.key.each_expr(&mut |e| {
                e.each(&mut |x| {
                    if let ast::ExprKind::Name(n) = &x.kind {
                        names.push(n.name);
                    }
                })
            });
            let around = g.around.borrow().clone();
            names.iter().any(|n| g.has_name(*n) || around.as_ref().is_some_and(|a| a.has_name(*n)))
        };
        // (a key narrowed by sets, `i: Nat: < len`: the names its sets read; a walk in a key
        // reads the names it makes, which are no names of the braces)
        let key_reads_braces = matches!(rule.key.kind, ast::PatternKind::Within { .. }) && reads_braces(self);
        // the key is the left of the statement: a field of a struct in it names the field, in
        // the rule's scope, hiding a name of that spelling outside (OPEN_QUESTIONS 145)
        self.note_left_structs(&rule.key);
        let names = if key_reads_braces { V::Any } else { self.pat_set(&rule.key, env)? };
        let name = match &rule.key.kind {
            ast::PatternKind::Name(n) => n.name.clone(),
            ast::PatternKind::Within { pattern, .. } => match &pattern.kind {
                ast::PatternKind::Name(n) => n.name.clone(),
                _ => graph_syntax::book::Sym::from(String::new()),
            },
            _ => graph_syntax::book::Sym::from(String::new()),
        };
        // (the key taken apart by `walk`, as an arm takes its value, unless it is one name, or
        // one name narrowed, that reads nothing around)
        let whole_name = !key_reads_braces && !name.is_empty() && !self.pattern_reads(&name, env)?;
        let span = rule.span;
        // (the same for every struct the braces make: asked once a rule, by where it is
        // written; finding it compares the rule's place with every definition's)
        let at = span.byte_range();
        let key = (rule as *const ast::Rule as usize, at.start, at.end);
        let owner = match self.rule_owners.get(&key) {
            Some(o) => o.clone(),
            None => {
                let o = self.definition_holding(span, rule);
                self.rule_owners.insert(key, o.clone());
                o
            }
        };
        Ok(Rc::new(RuleV {
            names,
            key: AstRef(&rule.key as *const ast::Pattern),
            name: if whole_name { name.to_string() } else { String::new() },
            value: AstRef(&rule.value as *const ast::Expr),
            env: env.clone(),
            fields: false,
            span,
            owner,
            whole,
            kept: Default::default(),
            kept_structs: Default::default(),
            keys_of_names: Default::default(),
            fold: Default::default(),
            key_reads_braces,
            provided: Default::default(),
            key_layout: Default::default(),
            as_use: Default::default(),
        }))
    }

    /// The name of the definition whose statements hold the place `span`, for errors and for
    /// the settings of a rule written there.
    fn definition_holding(&self, span: Span, rule: &ast::Rule) -> Option<String> {
        let inside = |outer: Span| {
            let (a, b) = (outer.start(), outer.end());
            let (x, y) = (span.start(), span.end());
            (a.line, a.column) <= (x.line, x.column) && (y.line, y.column) <= (b.line, b.column)
        };
        // (the statement that holds this rule itself, found by what it holds: a text the
        // `graph!` macro reads from a file has the same place for each of its parts, so the
        // places alone would name the first definition of the file)
        let holds = |st: &ast::Statement| {
            let mut found = false;
            st.right.each(&mut |e| {
                if let ast::ExprKind::Struct { entries } = &e.kind {
                    found |= entries.iter().any(|en| matches!(en, ast::Entry::Rule(r) if std::ptr::eq(&**r, rule)));
                }
            });
            found
        };
        let by = |f: &dyn Fn(&ast::Statement) -> bool| {
            self.defs
                .iter()
                .find(|d| {
                    d.sources.iter().any(|s| match s {
                        super::eval::Source::Stmt(st) => f(st),
                        _ => false,
                    })
                })
                .map(|d| d.name.clone())
        };
        by(&|st| inside(st.span) && holds(st)).or_else(|| by(&|st| inside(st.span)))
    }

    /// Whether `e` reads a field of a struct around, a member walked or a name a pattern made
    /// (`names` of `s: { names: [Str; _], seen[m for m in names]: None }`): a value given
    /// later, not a set the program names.
    fn read_from_around(&mut self, e: &ast::Expr, env: &Env) -> bool {
        let Some(n) = e.root_name() else { return false };
        !matches!(self.meaning(n, env, 0), super::eval::Meaning::Def { .. } | super::eval::Meaning::Outside)
    }

    /// What the rule says a field named `f` is, when `f` is one of its keys
    /// (`rule_key_of_name`). `this` is the struct the field is read from: the value the
    /// definition's name means (`RuleV::whole`).
    pub(crate) fn rule_value(
        &mut self,
        r: &Rc<RuleV>,
        f: &str,
        this: Option<&Rc<StructV>>,
        span: Span,
    ) -> R<Option<V>> {
        match self.rule_key_of_name(r, f, span)? {
            Some(key) => self.rule_at_kept(r, key, this, span).map(Some),
            None => Ok(None),
        }
    }

    /// The key the name `f` is to the rule, when it is one of its keys: the text `f`, or,
    /// for a rule whose keys are not texts, the whole number `f` spells (a field's name
    /// written as a number is a position, `forc::field_name_value`).
    pub(crate) fn rule_key_of_name(&mut self, r: &Rc<RuleV>, f: &str, span: Span) -> R<Option<V>> {
        // a rule over field names (`fields[k: S]: T`) is about fields, and any other about
        // entries, kept under names no field has (OPEN_QUESTIONS 159, `entries.rs`): the
        // two never meet
        if graph_syntax::book::is_entry_member(f) != !r.fields {
            return Ok(None);
        }
        // (decided once per name: a rule's keys do not change, and every element of a page
        // asks its rules about each of its fields, again and again)
        // (not a position, a number spelt as a name: a rule over numbers is read at as many
        // of them as the program asks for, and keeping each would hold memory for every key a
        // recurrence passes, `fold_up_to`)
        let position = f.starts_with(|c: char| c.is_ascii_digit() || c == '-') || graph_syntax::book::entry_key(f).is_some_and(|k| matches!(k, graph_syntax::book::EntryKey::Number(_)));
        if !position {
            if let Some(k) = r.keys_of_names.borrow().get(f) {
                return Ok(k.clone());
            }
        }
        let k = self.rule_key_of_name_once(r, f, span)?;
        if !position {
            r.keys_of_names.borrow_mut().insert(Rc::from(f), k.clone());
        }
        Ok(k)
    }

    fn rule_key_of_name_once(&mut self, r: &Rc<RuleV>, f: &str, span: Span) -> R<Option<V>> {
        // an entry: its key, the value it was kept under
        if !r.fields {
            let Some(key) = super::entries::entry_key_value(f) else { return Ok(None) };
            return Ok(match self.fits(&key, &r.names, span)? {
                Fit::Yes => Some(key),
                _ => None,
            });
        }
        let as_text = V::Val(Value::Str(Rc::from(f)));
        if self.fits(&as_text, &r.names, span)? == Fit::Yes {
            return Ok(Some(as_text));
        }
        // a position is a number, which a set of texts says nothing of
        let name = super::forc::field_name_value(f);
        if matches!(name, V::Val(Value::Num(_)))
            && !names_that_cannot_be_listed(&r.names)
            && self.fits(&name, &r.names, span)? == Fit::Yes
        {
            return Ok(Some(name));
        }
        Ok(None)
    }

    /// What the rule says its member at `key` is: what it writes, worked out with its name
    /// (`k` of `name[k: S]: T`) standing for `key`. The caller has seen that `key` is
    /// in the rule's keys.
    pub(crate) fn rule_at(&mut self, r: &Rc<RuleV>, key: V, this: Option<&Rc<StructV>>) -> R<V> {
        // a rule the provided part answers: its member at a struct of its inputs, as the
        // provided field of such a struct was; `None` there leaves it to what the rule writes.
        // (Here, inside what `rule_at_key` keeps and how it sees a rule read again over sets.)
        if let Some(op) = r.provided.get() {
            let span = r.span;
            if let super::library::ProvidedOp::Extern(i) = op {
                // (a Rust function's rule is read at the list of its inputs, `total[[orders, 5]]`)
                let given = StructV::new(vec![Piece::Given { name: graph_syntax::book::Sym::from("inputs".to_string()), val: key }], None, &self.made);
                return self.extern_value(i, &given, span);
            }
            if let V::Struct(ks) = &key {
                if let Some(v) = self.provided_answer(op, ks, span)? {
                    return Ok(v);
                }
            }
        }
        let mut m = Locals::default();
        let mut env = match (&r.whole, this) {
            (Some(group), Some(this)) => push_struct(&r.env, &group, &this),
            _ => r.env.clone(),
        };
        if r.name.is_empty() {
            // a struct key taken apart into names (`{ left: l, right: r }`): each name is the
            // key's field, worked out where the name is read, as a walk's member is
            // (`Frame::Member`): a field the rule does not read is not worked out (`b` of `a
            // or b`, OPEN_QUESTIONS 151)
            if let Some(fields) = self.key_names(&key, r)? {
                let V::Struct(sv) = &key else { unreachable!("`key_names` takes a struct") };
                for (name, field) in fields {
                    self.note_read(&key, &field);
                    env = push(&env, Frame::Member { name, of: sv.clone(), field });
                }
                return self.interp_expr(r.value.get(), &env);
            }
            // the key taken apart by its pattern, as an arm takes its value (seeing the names of
            // the struct it is written in, when its key reads them)
            let mut out = Vec::new();
            let at = if r.key_reads_braces { env.clone() } else { r.env.clone() };
            let fit = self.walk(&key, r.key.get(), &at, &mut out, true)?;
            if fit == Fit::No {
                return Ok(V::Never);
            }
            for (n, v) in out {
                m.insert(n, v);
            }
        } else {
            m.insert(graph_syntax::book::Sym::new(&r.name), key);
        }
        let env2 = push(&env, Frame::Local(m));
        self.interp_expr(r.value.get(), &env2)
    }

    /// For a struct key and a rule whose key pattern takes a struct apart into new names, one
    /// a field (`{ left: l, right: r }`): each name with its field. `None` for any other key
    /// or pattern, taken apart by `walk`.
    fn key_names(&mut self, key: &V, r: &Rc<RuleV>) -> R<Option<Vec<(String, String)>>> {
        let V::Struct(sv) = key else { return Ok(None) };
        // (what the pattern makes is the same at every key: found once for the rule)
        if r.key_layout.get().is_none() {
            let layout = self.key_layout(r)?;
            let _ = r.key_layout.set(layout);
        }
        let Some(Some(layout)) = r.key_layout.get() else { return Ok(None) };
        if !layout.iter().all(|(_, f)| sv.has(f)) {
            return Ok(None);
        }
        Ok(Some(layout.clone()))
    }

    /// The names a rule's key pattern makes, each with the field it takes (`key_names`), when
    /// it takes a struct apart into new names; `None` for any other pattern.
    pub(crate) fn key_layout(&mut self, r: &Rc<RuleV>) -> R<Option<Vec<(String, String)>>> {
        let ast::PatternKind::Struct { fields } = &r.key.get().kind else { return Ok(None) };
        let mut out: Vec<(String, String)> = Vec::with_capacity(fields.len());
        for fp in fields {
            let ast::PatternKind::Name(n) = &fp.pattern.kind else { return Ok(None) };
            // (a name something around says something about is a test, and a name written
            // twice asks the two parts to be equal: both read the field, so `walk` takes them)
            if out.iter().any(|(m, _)| *m == n.name.as_str()) || self.pattern_reads(&n.name, &r.env)? {
                return Ok(None);
            }
            out.push((n.name.to_string(), fp.field.name.to_string()));
        }
        Ok(Some(out))
    }

    /// What the rules of a struct say a field named `f` is, when one of them is about it; a
    /// value not known yet in that set.
    pub(crate) fn rules_for(&mut self, sv: &Rc<StructV>, f: &str, span: Span) -> R<Option<V>> {
        let mut acc: Option<V> = None;
        for p in sv.pieces.clone() {
            if let Piece::Rule(r) = p {
                if let Some(t) = self.rule_value(&r, f, Some(sv), span)? {
                    acc = Some(match acc {
                        None => t,
                        Some(a) => self.meet(a, t, span)?,
                    });
                }
            }
        }
        Ok(acc)
    }

    /// `b[key]` where `b` is a struct whose members are named (not a list) and `key` is no
    /// name it may have: the member at `key` (`member_by_rules`). A set of keys each of which
    /// is one value gives the set of the members at each. `None` (the Rust `Option`) where
    /// `b` is not such a struct: a list, read by position as before.
    pub(crate) fn member_of_named(&mut self, b: &V, key: &V, span: Span) -> R<Option<V>> {
        match b {
            V::Lazy(i) => match self.resolve_lazy(*i)? {
                Some(v) => self.member_of_named(&v, key, span),
                None => Ok(None),
            },
            V::Struct(sv) if !self.struct_is_list(sv)? => {
                // a key that arrives, one of a few values: the member at each, chosen as the
                // program runs by which it is (the last one where nothing else is left)
                if let V::Res(_, set) = key {
                    if let Some(vals) = few_values(set) {
                        let mut it = vals.into_iter().rev();
                        let last = it.next().expect("a set of values is not empty");
                        let mut acc = self.index(b.clone(), last, span)?;
                        for x in it {
                            let v = self.index(b.clone(), x.clone(), span)?;
                            let c = self.compare(ast::Compare::Eq, key.clone(), x, span)?;
                            acc = match c.bool_val() {
                                Some(true) => v,
                                Some(false) => acc,
                                None => match self.term_of(&c) {
                                    Some(t) => self.choice(t, v, acc),
                                    None => V::union(vec![v, acc]),
                                },
                            };
                        }
                        return Ok(Some(acc));
                    }
                }
                if let V::Union(xs) = key {
                    if xs.iter().all(|x| matches!(x, V::Val(_))) {
                        let mut out = Vec::with_capacity(xs.len());
                        for x in xs.iter() {
                            out.push(self.index(b.clone(), x.clone(), span)?);
                        }
                        return Ok(Some(V::union(out)));
                    }
                }
                Ok(Some(match self.need_struct(sv.clone(), span)? {
                    V::Struct(sv) => self.member_by_rules(&sv, key.clone(), span)?,
                    V::Guarded(c, x) => match &*x {
                        V::Struct(sv) => {
                            let v = self.member_by_rules(sv, key.clone(), span)?;
                            super::eval::guard(c, v)
                        }
                        _ => V::Never,
                    },
                    _ => V::Never,
                }))
            }
            _ => Ok(None),
        }
    }

    /// `x[key]` of a struct whose members are named (not a list), with `key` not a name it
    /// may have (not a text, nor a whole number from 0: a number below 0 or with a fraction,
    /// a struct, a tag, a set of keys): the member its rules say is at `key` (OPEN_QUESTIONS
    /// 139). Two rules about the key meet, as a field written twice does; where no rule is
    /// about it the member is `None`, as past the end of a list. Each rule keeps its member
    /// at a key that is one value (`rule_at_kept`).
    pub(crate) fn member_by_rules(&mut self, sv: &Rc<StructV>, key: V, span: Span) -> R<V> {
        self.rules_at(sv, &key, span)
    }

    /// What the rules of `sv` say its member at `key` is (`member_by_rules`).
    fn rules_at(&mut self, sv: &Rc<StructV>, key: &V, span: Span) -> R<V> {
        // a key that has no value reads no member: none either (a key with an empty field,
        // `inserted[{ x, into: never }]`, is empty)
        if key.is_never() {
            return Ok(V::Never);
        }
        let none = self.none_value();
        let mut acc: Option<V> = None;
        let mut some_not = false;
        for i in 0..sv.pieces.len() {
            let Piece::Rule(r) = &sv.pieces[i] else { continue };
            // (a rule over field names says nothing of entries, OPEN_QUESTIONS 159)
            if r.fields {
                continue;
            }
            let r = r.clone();
            // (a tail of the list a recurrence over lists is worked out at: its member is
            // kept already, and the tail is one of the rule's keys, as the list was)
            if let Some(t) = self.folded_tail(&r, key, span)? {
                acc = Some(match acc {
                    None => t,
                    Some(a) => self.meet(a, t, span)?,
                });
                continue;
            }
            // (a struct key with every field of a pattern that names them, `{ a, b }`: one of
            // the rule's keys, without asking the set)
            let quick = match (key, &r.names) {
                (V::Struct(ks), V::Rec(fs)) if fs.iter().all(|(n, s)| matches!(s, V::Any) && ks.has(n)) => Some(Fit::Yes),
                _ => None,
            };
            let fit = match quick {
                Some(f) => f,
                None => self.fits(key, &r.names, span)?,
            };
            let t = match fit {
                Fit::Yes => self.rule_at_key(&r, key.clone(), sv, span)?,
                Fit::No => continue,
                // some keys of a set are the rule's: their members, and `None` for the others
                Fit::Partly => {
                    some_not = true;
                    let at = self.meet(key.clone(), r.names.clone(), span)?;
                    self.rule_at_key(&r, at, sv, span)?
                }
                // a key known as the program runs: its member where it is one of the rule's
                Fit::Test(c) => {
                    let at = self.meet(key.clone(), r.names.clone(), span)?;
                    let t = self.rule_at_key(&r, at, sv, span)?;
                    self.choice(c, t, none.clone())
                }
            };
            acc = Some(match acc {
                None => t,
                Some(a) => self.meet(a, t, span)?,
            });
        }
        Ok(match acc {
            None => none,
            Some(v) if some_not => V::union(vec![v, none]),
            Some(v) => v,
        })
    }

    /// `rule_at`, for a key that may be a set of many keys or a key that arrives while the
    /// program runs. A rule that reads its own members again at such keys (`fib[n - 1]` with
    /// `n` from Rust) is a `fn` that recurses (`rule_reads_itself`).
    pub(crate) fn rule_at_key(&mut self, r: &Rc<RuleV>, key: V, sv: &Rc<StructV>, span: Span) -> R<V> {
        // read again while the set its members are in is being found (`rule_set_by_rounds`):
        // what has been found so far
        if !matches!(key, V::Val(_)) {
            let id = Rc::as_ptr(r) as usize;
            if let Some(i) = self.rule_frames.iter().rposition(|f| f.0 == id) {
                self.rule_frames[i].2 = true;
                let so_far = self.rule_frames[i].1.clone();
                return self.built_so_far(so_far);
            }
            // while the set a field of a list given later is in is being found (`residual.rs`,
            // `list_field_set`), a rule it reads at keys given later that reads itself there
            // (`inserted`, of `sorted`) is found the same way: its members' set from what it
            // writes
            let finding = !self.rule_frames.is_empty()
                || self.list_field_frames.iter().any(|f| matches!(f.stand_in, super::residual::StandIn::SoFar(_)));
            if finding && !list_key(&key) && !self.known(&key) {
                return self.rule_set_by_rounds(r, key, sv, span);
            }
        }
        // (one value: a list is one when it is made of values)
        if matches!(key, V::Val(_)) || list_key(&key) {
            return self.rule_at_kept(r, key, Some(sv), span);
        }
        // a struct key that is one value (its fields each one value: `power[{ base: 2, n: 10
        // }]`) is a key like a number: its member is what the rule writes for it, as a narrowed
        // struct's field is (no set of keys, so no `fn` that recurses)
        if let V::Struct(s) = &key {
            // (in the plain way of working out values, a key is kept by its twin only where its
            // definition's values are keyed, as a narrowed struct is: `twin_counts`; a key that
            // is not is worked out where it is read, below, as the narrowed struct's field was)
            if self.declare == 0 && self.residual == 0 && self.over_set == 0 {
                let t = self.twin(s.clone(), span)?;
                if !Rc::ptr_eq(&t, s) || t.has_key.get() {
                    return self.rule_at_struct_kept(r, t, sv, span);
                }
            } else if self.declare == 0 {
                if let Some(t) = self.struct_key_twin(s, span) {
                    return self.rule_at_struct_kept(r, t, sv, span);
                }
            }
            if self.declare == 0 {
                // (one value too long to keep by, a parser's list of tokens: worked out each
                // time it is read; a field given later, `or`'s right, is no value yet). Outside
                // a choice made as the program runs and a walk over a set, a key whose fields are
                // each one value at their top (a struct or a list there taken as one, not looked
                // into) is worked out where it is read, as a narrowed struct's field is: `known`
                // works out every field of every struct the key holds, a parser's whole tree at
                // each step.
                let later = s.pieces.iter().any(|p| matches!(p, Piece::Later { .. }));
                if !later && ((self.residual == 0 && self.over_set == 0 && self.fields_one_value(s)) || self.known(&key)) {
                    return self.rule_at(r, key, Some(sv));
                }
            }
        }
        if let Some(i) = self.rule_sets_open.iter().rposition(|(o, _)| Rc::ptr_eq(o, r)) {
            let first = self.rule_sets_open[i].1.clone();
            return self.rule_reads_itself(r, key, &first, sv, span);
        }

        // a rule over lists that reads itself at its key's rest, read at a set of lists (a
        // topic before it is given, a list Rust gives): its member is in the set it says, as
        // the step of the `fn` it is in Rust, never its first step written out. (Written out,
        // a member that is a struct reads the rule again only when its fields are read, after
        // this read is done, and so without end.)
        if self.declare == 0 && matches!(r.names, V::ListSet(_)) && !matches!(key, V::Val(_)) {
            let reads_rest = r.owner.as_deref().is_some_and(|owner| !rule_reads_written(r.value.get(), r.key.get(), owner).0.is_empty());
            if reads_rest {
                let set = match &key {
                    V::Res(_, s) => (**s).clone(),
                    other => other.clone(),
                };
                return self.rule_reads_itself(r, key, &set, sv, span);
            }
        }
        let set = match &key {
            V::Res(_, s) => (**s).clone(),
            other => other.clone(),
        };
        self.rule_sets_open.push((r.clone(), set.clone()));
        let v = self.rule_at(r, key.clone(), Some(sv));
        self.rule_sets_open.pop();
        let v = v?;
        // a rule that read itself while this member was worked out is a `fn` that recurses:
        // this read is a step of it too, so the member at this key is kept with the others
        // (`fib[n]` is `fib(n)`, not the first step of `fib` written out)
        let kd = self.to_desc(&set);
        let n = self.cx.templates.len();
        let made = self.rule_tpls.iter().find(|(o, d, t)| Rc::ptr_eq(o, r) && **d == *kd && *t < n).map(|x| x.2);
        if let (Some(tpl), Some(at)) = (made, self.term_of(&key)) {
            let declared = self.rule_declared(r, sv, span)?;
            let d = self.to_desc(&declared);
            let mut args = vec![at];
            if !self.cx.building.contains(&tpl) {
                args.extend(self.cx.templates[tpl].captured.clone());
            }
            let t = self.cx.term(crate::cx::Term::Call(tpl, args), d);
            return self.view(t, declared);
        }
        Ok(v)
    }

    /// The member of `r` at `key`, a key given later, while a set is being found: what the
    /// rule writes worked out with its reads of itself standing for what has been found so
    /// far, from nothing, until nothing new is found (a list of more and more members taken
    /// as every list of them). One that does not read itself is what it writes.
    fn rule_set_by_rounds(&mut self, r: &Rc<RuleV>, key: V, sv: &Rc<StructV>, span: Span) -> R<V> {
        const ROUNDS: usize = 12;
        let id = Rc::as_ptr(r) as usize;
        let set = match &key {
            V::Res(_, s) => (**s).clone(),
            other => other.clone(),
        };
        let mut so_far = V::Never;
        for round in 0..ROUNDS {
            self.rule_frames.push((id, so_far.clone(), false));
            self.rule_sets_open.push((r.clone(), set.clone()));
            let v = self.forgetting_after(|ev| ev.rule_at(r, key.clone(), Some(sv)));
            self.rule_sets_open.pop();
            let (_, _, again) = self.rule_frames.pop().expect("pushed above");
            let v = v?;
            if !again {
                return Ok(v);
            }
            let got = self.plain_set(v);
            if self.includes(&got, &so_far)? {
                return self.built_so_far(so_far);
            }
            let mut next = V::union(vec![so_far.clone(), got]);
            if round >= 1 && self.set_text(&next, 0) == self.set_text(&so_far, 0) {
                return self.built_so_far(so_far);
            }
            if round >= 1 {
                next = self.widened_lists(next, None, &[])?;
                // (nothing new once taken as every list of those members)
                if self.includes(&next, &so_far)? {
                    return self.built_so_far(next);
                }
            }
            so_far = next;
        }
        // nothing settled: the set it says
        let declared = self.rule_declared(r, sv, span)?;
        let d = self.to_desc(&declared);
        let t = self.fresh_sym(d);
        self.view(t, declared)
    }

    /// Whether each field of the struct `s` is one value at its top: a value, or a struct or a
    /// list (not looked into, as a narrowed struct's given is not). A set there (`[Int32; _]`
    /// met with a set that mentions itself) is not.
    fn fields_one_value(&mut self, s: &Rc<StructV>) -> bool {
        for f in s.fields() {
            self.lenient += 1;
            let x = self.field(s, &f, Span::call_site());
            self.lenient -= 1;
            let x = match x {
                Ok(V::Lazy(i)) => match self.resolve_lazy(i) {
                    Ok(Some(v)) => v,
                    _ => return false,
                },
                Ok(x) => x,
                Err(_) => return false,
            };
            if !matches!(x, V::Val(_) | V::Struct(_) | V::List(_) | V::Gen(..)) {
                return false;
            }
        }
        true
    }

    /// The struct a struct given as a key is, when it is one value: the one made before with
    /// the same key (`twins.rs`). `None` for a set of many structs.
    fn struct_key_twin(&mut self, s: &Rc<StructV>, span: Span) -> Option<Rc<StructV>> {
        self.struct_as_key(s, span)
    }

    /// `rule_at` at a key that is a struct of one value, kept by the rule per key as a member
    /// at a number is (`rule_at_kept`): asked again, it is what was found; read again while it
    /// is worked out, it needs itself and has no value.
    fn rule_at_struct_kept(&mut self, r: &Rc<RuleV>, key: Rc<StructV>, sv: &Rc<StructV>, span: Span) -> R<V> {
        if r.whole.is_some() || self.vol_on() || self.ins.is_some() {
            return self.rule_at(r, V::Struct(key), Some(sv));
        }
        let mk = (self.memo_prefix(), Rc::as_ptr(&key) as usize);
        // (the members whose keys nothing holds any more let go of, once the table doubled)
        {
            let mut kept = r.kept_structs.borrow_mut();
            if kept.len() >= 1024 && kept.len().is_power_of_two() {
                kept.retain(|_, (k, _)| k.strong_count() > 0);
            }
        }
        match r.kept_structs.borrow().get(&mk) {
            Some((k, _)) if k.strong_count() == 0 => {}
            Some((_, Slot::Done(v))) => return Ok(v.clone()),
            Some((_, Slot::Failed(e))) => return Err((**e).clone()),
            Some((_, Slot::Busy)) => {
                return err(
                    "E-NEVER",
                    span,
                    "this member needs itself: working it out reads it again, so it has no value",
                )
            }
            None => {}
        }
        r.kept_structs.borrow_mut().insert(mk, (Rc::downgrade(&key), Slot::Busy));
        let v = self.rule_at(r, V::Struct(key.clone()), Some(sv));
        let slot = match &v {
            Ok(v) => Slot::Done(v.clone()),
            Err(e) => Slot::Failed(Box::new(e.clone())),
        };
        r.kept_structs.borrow_mut().insert(mk, (Rc::downgrade(&key), slot));
        v
    }

    /// A rule read again at a key that is not one value while its member at such a key is
    /// worked out (`first`, the set of the key it was first read at). Its members are in the
    /// set the rule says (`rule_declared`), as a field that combines with itself says its set
    /// (OPEN_QUESTIONS 139): at a set of keys that set, and at a key that arrives a step of
    /// the `fn` the rule is in Rust (`rule_template`), given the key.
    fn rule_reads_itself(&mut self, r: &Rc<RuleV>, key: V, first: &V, sv: &Rc<StructV>, span: Span) -> R<V> {
        let id = Rc::as_ptr(r) as usize;
        // (the set being worked out reads the rule again: what is said there is the whole set)
        if self.rule_saying.contains(&id) {
            return Ok(V::Any);
        }
        let declared = self.rule_declared(r, sv, span)?;
        let at = match &key {
            V::Res(..) | V::Choice(..) | V::Guarded(..) => self.term_of(&key),
            _ => None,
        };
        let d = self.to_desc(&declared);
        // (at a set of keys: a member of the set said, any of it, as for a field that
        // combines with itself asked again over sets)
        let Some(at) = at else {
            let t = self.fresh_sym(d);
            return self.view(t, declared);
        };
        // (a rule over lists whose members are not numbers or Bools (a list, or a struct where
        // the program is not lowered for Rust): a member of the set it says, any of it, as at a
        // set of keys. Its Rust is no `fn` of the evaluator's but the generator's: read at a
        // topic, one value kept and stepped by each new member)
        let by_value = matches!(self.cx.repr_of(&d, span), Ok(crate::graph::Repr::Int(_) | crate::graph::Repr::F64 | crate::graph::Repr::F32 | crate::graph::Repr::Bool));
        // (a struct, read at a list Rust gives: a `fn` of its own, whose members are made in
        // the store of the set it says, `Trend`, and its `before` the member its loop keeps)
        let a_struct = matches!(declared, V::Struct(_)) && self.for_rust;
        if !by_value && !a_struct && matches!(r.names, V::ListSet(_)) {
            let t = self.fresh_sym(d);
            return self.view(t, declared);
        }
        if !a_struct && self.cx.repr_of(&d, span).is_err() {
            let set = self.set_text(&declared, 0);
            return err(
                "E-RULE",
                span,
                format!(
                    "this rule reads its own members at keys that arrive as the program runs, and \
                     says they are in `{set}`, which has no Rust type to hold them"
                ),
            )
            .map_err(|e: super::Error| {
                e.with_help("say a set with a Rust type before the member, as `fib[n: Nat]: UInt64: …`")
            });
        }
        if self.fits(&key, first, span)? != Fit::Yes {
            let (k, f) = (self.set_text(&key, 0), self.set_text(first, 0));
            return super::eval::unsupported(
                span,
                &format!(
                    "a rule that reads its own members at a key (`{k}`) outside the keys it was first read at (`{f}`)"
                ),
            );
        }
        let tpl = self.rule_template(r, sv, first, &declared, &d, span)?;
        let mut args = vec![at];
        if !self.cx.building.contains(&tpl) {
            args.extend(self.cx.templates[tpl].captured.clone());
        }
        let t = self.cx.term(crate::cx::Term::Call(tpl, args), d);
        // (named for the rule, where Rust keeps it: `trend[xs]` in a step `trend`)
        if let Some(owner) = r.owner.clone() {
            self.cx.name_term(t, &owner, true);
        }
        self.view(t, declared)
    }

    /// The set a rule says its members are in: what it writes worked out with `match` giving
    /// `_` (`declare`), its name standing for every key, as for a field that combines with
    /// itself (`self_call`). A rule that says none (`fib[n: Nat]: match n { … }`) is
    /// refused here, where it reads its own members at keys not known when compiling: the
    /// set of its answer would be needed before the answer is worked out.
    pub(crate) fn rule_declared(&mut self, r: &Rc<RuleV>, sv: &Rc<StructV>, span: Span) -> R<V> {
        let id = Rc::as_ptr(r) as usize;
        if let Some(v) = self.rule_sets_said.get(&id) {
            return Ok(v.clone());
        }
        let mut v = self.rule_says(r, sv)?;
        // the other rules of the struct about the same keys say it too (`fib[n: Nat]: UInt64`
        // met with `fib[n: Nat]: match n { … }`): what they say meets
        for i in 0..sv.pieces.len() {
            let Piece::Rule(r2) = &sv.pieces[i] else { continue };
            if Rc::ptr_eq(r2, r) {
                continue;
            }
            let r2 = r2.clone();
            if self.fits(&r.names, &r2.names, span)? != Fit::Yes {
                continue;
            }
            let w = self.rule_says(&r2, sv)?;
            v = self.meet(v, w, span)?;
        }
        if matches!(v, V::Any) {
            let name = r.owner.clone().unwrap_or_else(|| "this rule".into());
            return err(
                "E-RULE",
                span,
                format!(
                    "`{name}` reads its own members at keys not known when compiling, and does not \
                     say the set they are in: each member's set would be needed before it is worked out"
                ),
            )
            .map_err(|e: super::Error| {
                e.with_because("a member that reads itself says its set, as a field that combines with itself does (OPEN_QUESTIONS 139)")
                    .with_help(format!("say the set before what the rule writes: `{name}[{}: …]: UInt64: …`", r.name))
            });
        }
        self.rule_sets_said.insert(id, v.clone());
        Ok(v)
    }

    /// What a rule says its members are, worked out with `match` giving `_` (`declare`): a
    /// set, `_` where it says none.
    fn rule_says(&mut self, r: &Rc<RuleV>, sv: &Rc<StructV>) -> R<V> {
        let id = Rc::as_ptr(r) as usize;
        self.rule_saying.push(id);
        self.declare += 1;
        let v = self.rule_at(r, r.names.clone(), Some(sv));
        self.declare -= 1;
        self.rule_saying.pop();
        let v = v?;
        let v = match v {
            V::Lazy(i) => self.resolve_lazy(i)?.unwrap_or(V::Lazy(i)),
            other => other,
        };
        // (a `match` standing for `_` there is a value of that set: the set is what is said)
        Ok(match v {
            V::Res(_, s) => (*s).clone(),
            other => other,
        })
    }

    /// The template a rule that reads its own members is as the program runs: its key a
    /// parameter in `keys` (the set of the key it was first read at), its answer in
    /// `declared`, its reads of itself `Term::Call`s of it. Made once for each rule and set of
    /// keys; in Rust a `fn` that recurses, whose answers are kept as the definition's
    /// `build.memoize` says (`lower.rs`, `postlude_answers`).
    fn rule_template(
        &mut self,
        r: &Rc<RuleV>,
        sv: &Rc<StructV>,
        keys: &V,
        declared: &V,
        rd: &Rc<crate::value::Desc>,
        span: Span,
    ) -> R<usize> {
        let kd = self.to_desc(keys);
        let n = self.cx.templates.len();
        if let Some((_, _, t)) = self.rule_tpls.iter().find(|(o, d, t)| Rc::ptr_eq(o, r) && **d == *kd && *t < n) {
            return Ok(*t);
        }
        let name = r.owner.clone().unwrap_or_else(|| "member".into());
        let tpl_index = self.cx.templates.len();
        self.rule_tpls.push((r.clone(), kd.clone(), tpl_index));
        let (r2, sv2, keys2) = (r.clone(), sv.clone(), keys.clone());
        // (a template with no field's name: the member of a rule, `fib`'s member at `n`)
        let built = self.build_template(
            "",
            vec![kd.clone()],
            Some(rd.clone()),
            move |ev, _tpl, ps| {
                let k = ev.view(ps[0], keys2)?;
                let saved = ev.save();
                let v = ev.rule_at(&r2, k, Some(&sv2));
                ev.restore(saved);
                v
            },
            span,
        );
        let t = match built {
            Ok((t, _)) => t,
            Err(e) => {
                self.rule_tpls.retain(|(o, d, t)| !(Rc::ptr_eq(o, r) && **d == *kd && *t == tpl_index));
                return Err(e);
            }
        };
        if t != tpl_index {
            for x in self.rule_tpls.iter_mut() {
                if x.2 == tpl_index {
                    x.2 = t;
                }
            }
        }
        let _ = declared;
        self.rule_calls.insert(t, (name, match r.name.is_empty() {
            true => key_text(r.key.get()),
            false => r.name.clone(),
        }));
        Ok(t)
    }

    /// `rule_at`, kept by the rule per key (`RuleV::kept`) when the key is one value: asked
    /// again, it is what was found, an error included. A member read again while it is
    /// worked out needs itself, and has no value. Not kept: a rule that reads the value its
    /// definition names (`RuleV::whole`, whose members depend on the struct read), and
    /// anything in a run on events (`vol_on`, `ins`), whose rounds keep what each read.
    pub(crate) fn rule_at_kept(&mut self, r: &Rc<RuleV>, key: V, this: Option<&Rc<StructV>>, span: Span) -> R<V> {
        // a member of a list given later read again, at the same key, of a part of that list
        // (`count[x]`'s `rest.count[x]`): it would be worked out over each shorter part, as
        // many as the list may have members; as the program runs, not built yet
        // (the list: the struct the rule is read from, or the one around its braces)
        let list_of = |sv: &StructV| {
            sv.pieces.iter().find_map(|p| match p {
                Piece::Given { name, val: V::Res(t, _) } if name.as_str() == "self" => Some(*t),
                _ => None,
            })
        };
        let on_list = match (&key, this) {
            (V::Val(_), Some(sv)) => list_of(sv).or_else(|| {
                let mut cur = Some(r.env.clone());
                while let Some(e) = cur {
                    if let Frame::Struct { this, .. } = &e.frame {
                        if let Some(t) = list_of(this) {
                            return Some(t);
                        }
                    }
                    cur = e.parent.clone();
                }
                None
            }),
            _ => None,
        };
        if let (Some(t), V::Val(k)) = (on_list, &key) {
            let rk = r.key.get() as *const ast::Pattern as usize;
            let again = self.list_rule_reads.iter().any(|(p, t0, k0)| *p == rk && k0 == k && self.term_is_tail_of(t, *t0));
            if again {
                let name = r.owner.clone().unwrap_or_else(|| "this member".into());
                return unsupported(
                    span,
                    &format!("a member of `{name}` of a list given later that reads itself at the list's rest with the same key, worked out as the program runs"),
                );
            }
            self.list_rule_reads.push((rk, t, k.clone()));
            let v = self.rule_at_kept_plain(r, key, this, span);
            self.list_rule_reads.pop();
            return v;
        }
        self.rule_at_kept_plain(r, key, this, span)
    }

    fn rule_at_kept_plain(&mut self, r: &Rc<RuleV>, key: V, this: Option<&Rc<StructV>>, span: Span) -> R<V> {
        if list_key(&key) {
            return self.rule_at_list(r, key, this, span);
        }
        let V::Val(k) = &key else { return self.rule_at(r, key, this) };
        if r.whole.is_some() || self.vol_on() || self.ins.is_some() {
            return self.rule_at(r, key, this);
        }
        let mk = (self.memo_prefix(), k.clone());
        match r.kept.borrow().get(&mk) {
            Some(Slot::Done(v)) => return Ok(v.clone()),
            Some(Slot::Failed(e)) => return Err((**e).clone()),
            Some(Slot::Busy) => {
                return err(
                    "E-NEVER",
                    span,
                    "this member needs itself: working it out reads it again, so it has no value",
                )
            }
            None => {}
        }
        // a recurrence (`postlude.folds`): the members before this key worked out first, from
        // the least key up, so that no read waits on a chain of others; of those only the
        // window the next ones read is kept
        if let Value::Num(n) = k {
            if n.is_integer() && self.declare == 0 {
                if let Some((from, window)) = self.rule_fold(r, span)? {
                    if **n > from {
                        self.fold_up_to(r, n, &from, window, this, span)?;
                    }
                }
            }
        }
        r.kept.borrow_mut().insert(mk.clone(), Slot::Busy);
        let v = self.rule_at(r, key, this);
        let slot = match &v {
            Ok(v) => Slot::Done(v.clone()),
            Err(e) => Slot::Failed(Box::new(e.clone())),
        };
        r.kept.borrow_mut().insert(mk, slot);
        v
    }

    /// Works out every field of `v`, a member a recurrence keeps, and of the structs they
    /// hold (a few levels down, each struct once): errors are left where they are, for the read
    /// that needs the field.
    fn work_fields_out(&mut self, v: &V, seen: &mut Vec<usize>, depth: usize, span: Span) {
        let V::Struct(sv) = v else { return };
        let id = Rc::as_ptr(sv) as usize;
        if depth > 4 || seen.contains(&id) {
            return;
        }
        seen.push(id);
        self.lenient += 1;
        for f in sv.fields() {
            if let Ok(x) = self.field(sv, &f, span) {
                self.work_fields_out(&x, seen, depth + 1, span);
            }
        }
        self.lenient -= 1;
    }

    /// The member of `r` at `key` kept by a recurrence over a list being worked out
    /// (`rule_at_list`), when `key` is one of its tails.
    fn folded_tail(&mut self, r: &Rc<RuleV>, key: &V, span: Span) -> R<Option<V>> {
        if self.list_folds.is_empty() || !list_key(key) {
            return Ok(None);
        }
        let id = Rc::as_ptr(r) as usize;
        let Some(i) = self.list_folds.iter().rposition(|f| f.0 == id) else { return Ok(None) };
        let m = self.list_count(key, span)?;
        match self.list_folds[i].1.get(&m) {
            Some(v) => v.clone().map(Some),
            None => Ok(None),
        }
    }

    /// `rule_at` at a key that is a list. A rule that reads itself only at the list's tails
    /// (`monitor[rest]` with `[x, ..rest]` the key taken apart: `postlude.folds`, its keys
    /// counted by their lengths, from `[]`) works its members out from the shortest tail up,
    /// keeping only the `window` before the one being worked out, so that no read waits on a
    /// chain of others and what is held does not grow with the list. Read again inside that
    /// work, the member at a tail is the one kept.
    fn rule_at_list(&mut self, r: &Rc<RuleV>, key: V, this: Option<&Rc<StructV>>, span: Span) -> R<V> {
        let plain = self.declare == 0 && r.whole.is_none() && !self.vol_on() && self.ins.is_none();
        if !plain || self.list_ends(&key)? != Some(true) {
            return self.rule_at(r, key, this);
        }
        let id = Rc::as_ptr(r) as usize;
        if let Some(i) = self.list_folds.iter().rposition(|f| f.0 == id) {
            let m = self.list_count(&key, span)?;
            if let Some(v) = self.list_folds[i].1.get(&m) {
                return v.clone();
            }
            return self.rule_at(r, key, this);
        }
        let window = match self.rule_fold(r, span)? {
            Some((from, window)) if num_traits::Zero::is_zero(&from) => window,
            _ => return self.rule_at(r, key, this),
        };
        // the tails, longest first
        let n = self.list_count(&key, span)?;
        let mut tails = Vec::with_capacity(n + 1);
        let mut cur = key;
        for _ in 0..n {
            let next = self.get_field(cur.clone(), "rest", span)?;
            tails.push(cur);
            cur = next;
        }
        tails.push(cur);
        self.list_folds.push((id, Default::default()));
        let mut last = None;
        for len in 0..=n {
            let t = tails.pop().expect("one tail for each length");
            let v = self.rule_at(r, t, this);
            // a member that is a struct has its fields worked out now, while the members they
            // read are kept: read later, a field would ask for one the window has let go of,
            // and work the recurrence out again from `[]`
            if let Ok(m) = &v {
                let mut seen = Vec::new();
                self.work_fields_out(m, &mut seen, 0, span);
            }
            let top = self.list_folds.last_mut().expect("pushed above");
            top.1.insert(len, v.clone());
            if len >= window {
                top.1.remove(&(len - window));
            }
            if v.is_err() || len == n {
                last = Some(v);
                break;
            }
        }
        self.list_folds.pop();
        last.expect("the member at the whole list")
    }

    /// Whether the rule is a recurrence with a fixed window (`postlude.folds`, given its
    /// definition's settings and how it reads its own members, `rule_reads_written`): its
    /// least key and the window, or `None`. Asked once per rule, and only of a rule that reads
    /// its own members a few keys back.
    pub(crate) fn rule_fold(&mut self, r: &Rc<RuleV>, span: Span) -> R<Option<(crate::value::Rat, usize)>> {
        if let Some(f) = r.fold.borrow().as_ref() {
            return Ok(f.clone());
        }
        // (a mark while it is asked: the pass's own work may read rules)
        *r.fold.borrow_mut() = Some(None);
        let found = self.rule_fold_asked(r, span);
        let f = match found {
            Ok(f) => f,
            Err(e) => {
                *r.fold.borrow_mut() = None;
                return Err(e);
            }
        };
        *r.fold.borrow_mut() = Some(f.clone());
        Ok(f)
    }

    fn rule_fold_asked(&mut self, r: &Rc<RuleV>, span: Span) -> R<Option<(crate::value::Rat, usize)>> {
        use num_traits::ToPrimitive;
        let Some(owner) = r.owner.clone() else { return Ok(None) };
        let (back, other) = rule_reads_written(r.value.get(), r.key.get(), &owner);
        if back.is_empty() {
            return Ok(None);
        }
        // (a rule over lists: its keys counted by their lengths, from `[]`)
        let from = match &r.names {
            V::ListSet(_) => Some(crate::value::Rat::from_integer(0.into())),
            other => whole_from(other),
        };
        let from_i = from.as_ref().and_then(|f| f.to_integer().to_i128());
        let reads = super::lower::rule_reads_text(&back, other, from_i);
        let reads = self.fact_value(&reads, span)?;
        let def = self.by_name.get(&owner).copied();
        let v = self.postlude_choice_with("folds", def, vec![("reads".to_string(), reads)], span)?;
        let Some((f, window)) = super::lower::folded_of(self, &v, span)? else { return Ok(None) };
        // (the checker: a fold how it reads itself does not allow is an error)
        if from_i != Some(f) || back.iter().any(|c| *c as u128 > window as u128) || other {
            return err(
                "E-POSTLUDE",
                span,
                format!("`postlude.folds` of `{owner}` folds it from {f} with a window of {window}, which how it reads its own members does not allow"),
            );
        }
        Ok(from.map(|from| (from, window)))
    }

    /// Works out the members of `r` before the key `n` from the least key `from` up, each
    /// kept until the `window` after it are, so that each reads only members kept already and
    /// no read waits on a chain of others. Starts past the members whose window is kept
    /// already (a key read before). A member worked out here that the program does not read
    /// is let go of once the window has passed it; one already kept stays. Errors are kept
    /// as values are, for the read that needs them.
    fn fold_up_to(&mut self, r: &Rc<RuleV>, n: &crate::value::Rat, from: &crate::value::Rat, window: usize, this: Option<&Rc<StructV>>, span: Span) -> R<()> {
        use crate::value::Rat;
        let prefix = self.memo_prefix();
        let one = Rat::from_integer(1.into());
        let kept_at = |r: &Rc<RuleV>, k: &Rat| -> bool {
            *k < *from || r.kept.borrow().contains_key(&(prefix, Value::Num(Rc::new(k.clone()))))
        };
        // the window before `n` kept already: nothing to do
        let window_before = |r: &Rc<RuleV>, k: &Rat| -> bool {
            let mut j = k - &one;
            for _ in 0..window {
                if !kept_at(r, &j) {
                    return false;
                }
                j -= &one;
            }
            true
        };
        if window_before(r, n) {
            return Ok(());
        }
        // where to start: past the greatest key below `n` whose window is kept, with it
        let mut below: Vec<Rat> = r
            .kept
            .borrow()
            .keys()
            .filter(|(p, _)| *p == prefix)
            .filter_map(|(_, v)| match v {
                Value::Num(x) if x.is_integer() && **x < *n && **x >= *from => Some((**x).clone()),
                _ => None,
            })
            .collect();
        below.sort();
        let mut k = from.clone();
        for j in below.into_iter().rev() {
            if window_before(r, &(&j + &one)) {
                k = j + &one;
                break;
            }
        }
        let mut fresh: std::collections::VecDeque<Rat> = std::collections::VecDeque::new();
        while k < *n {
            if !kept_at(r, &k) {
                let key = V::Val(Value::Num(Rc::new(k.clone())));
                // (a member that has no value is kept so, for a read that needs it; the read
                // asked for then works out what it needs as it would have, from there)
                let worked = self.rule_at_kept(r, key, this, span);
                fresh.push_back(k.clone());
                if worked.is_err() {
                    break;
                }
            }
            // the members the window has passed, worked out here, let go of
            let oldest = &k - Rat::from_integer((window as i64 - 1).into());
            while fresh.front().is_some_and(|f| *f < oldest) {
                let f = fresh.pop_front().expect("just seen");
                r.kept.borrow_mut().remove(&(prefix, Value::Num(Rc::new(f))));
            }
            k += &one;
        }
        Ok(())
    }

    /// Whether `src`, walked by `name[k: src]: T`, is the keys of a rule rather than
    /// something the `for` walks to write fields: a set whose members are not names that
    /// can be listed. A struct that is not a list (`Money`, the set of every value it
    /// says; a struct is walked only as its fields, `for [k, v] in s`), a set of numbers that
    /// does not end or is not whole (`Nat`, `Int`, `F64`), tags. A list, a range and a
    /// set that can be listed (`in xs`, `0..5`) are walked as before.
    pub(crate) fn keys_of_a_rule(&mut self, src: &V, clause: &ast::Clause) -> R<bool> {
        if clause.fields || !matches!(clause.pattern.kind, ast::PatternKind::Name(_)) {
            return Ok(false);
        }
        self.rule_keys(src)
    }

    fn rule_keys(&mut self, src: &V) -> R<bool> {
        use crate::value::Desc;
        Ok(match src {
            V::Struct(sv) => !self.struct_is_list(sv)?,
            V::Ty(d) => match &**d {
                // a range that ends is walked; a set of lists from Rust is lists
                Desc::Range { lo: Some(_), hi: Some(_), whole: true } => false,
                Desc::Never | Desc::VecT(..) | Desc::Array(..) | Desc::MapT(_) | Desc::Extern(_) => false,
                _ => true,
            },
            V::Num(ns) => !(ns.is_whole() && ns.members(100_000).is_some()),
            // (not `_`: a field nobody narrowed, read while only sets are asked, may be a
            // list once it is given)
            V::Cmp(..) | V::Sect(_) | V::Regex(_) => true,
            V::Val(Value::Tag(..)) => true,
            // a union of names that can be listed (`"a" | "b"`) is walked; one with any
            // other member is keys
            V::Union(xs) => {
                let mut any = false;
                for x in xs.iter() {
                    let named = matches!(x, V::Val(Value::Str(_)))
                        || matches!(x, V::Val(Value::Num(r)) if crate::value::is_whole(r));
                    if !named {
                        if super::lists::is_list_value(x) || !self.rule_keys(x)? && !matches!(x, V::Val(_)) {
                            return Ok(false);
                        }
                        any = true;
                    }
                }
                any
            }
            V::Inter(xs) => {
                let mut any = false;
                for x in xs.iter() {
                    if super::lists::is_list_value(x) || matches!(x, V::Listed(_) | V::Gen(..) | V::Res(..)) {
                        return Ok(false);
                    }
                    any |= self.rule_keys(x)?;
                }
                any
            }
            _ => false,
        })
    }

    /// Notes that the rule `r` left the field `f` of `sv` empty, where it had `before`: the
    /// error that names the field names the rule. `none` when what the rule says of `f` is
    /// `never`: that there is no member of that name.
    pub(crate) fn note_rule_refusal(&mut self, sv: &Rc<StructV>, f: &str, before: &V, r: &Rc<RuleV>, none: bool) {
        let _ = sv;
        let key = (Rc::as_ptr(r) as usize, f.to_string());
        if self.rule_refusals.contains_key(&key) {
            return;
        }
        let was = match before {
            V::Any => None,
            _ => {
                let saved = self.lenient;
                self.lenient += 1;
                let t = self.show_value(before, Span::call_site()).ok();
                self.lenient = saved;
                t.filter(|t| t.len() <= 60)
            }
        };
        let in_prelude = super::eval::in_library(&r.env);
        let (rule, which) = match &r.owner {
            Some(n) if in_prelude => (format!("`{n}`"), format!("`{n}` (prelude)")),
            Some(n) => (format!("`{n}`"), format!("`{n}` (line {})", r.span.start().line)),
            None => (
                format!("the rule on line {}", r.span.start().line),
                format!("the rule on line {}", r.span.start().line),
            ),
        };
        let names = match &r.names {
            V::Ty(d) if matches!(**d, crate::value::Desc::Str) => "every member".to_string(),
            V::Regex(x) if x.src == f => format!("every member named `{f}`"),
            V::Regex(x) => format!("every member whose name is in `r\"{}\"`", x.src),
            other => {
                let t = self.set_text(&other.clone(), 0);
                format!("every member whose name is in `{t}`")
            }
        };
        let what = super::eval::quoted(r.value.get());
        self.rule_refusals.insert(
            key,
            RuleRefusal {
                rule,
                says: match none {
                    true => format!("{which} says there is no member named `{f}`"),
                    false => format!("{which} says {names} is in the set {what}"),
                },
                what,
                was,
                none,
            },
        );
    }
}

/// What a rule that left a field empty is said with (`note_rule_refusal`): the rule, by
/// name (`` `Deep` ``) where it has one; what it says; the set it needs the field in; and
/// the value the field had without it, when that is one value.
#[derive(Clone)]
pub(crate) struct RuleRefusal {
    pub rule: String,
    pub says: String,
    pub what: String,
    pub was: Option<String>,
    /// What the rule says of the field is `never`: no member has that name.
    pub none: bool,
}

/// A rule's key pattern as written (`n: Nat`).
pub(crate) fn key_text(p: &ast::Pattern) -> String {
    p.span.source_text().unwrap_or_else(|| {
        let t = p.to_string();
        match t.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
            Some(inner) => inner.to_string(),
            None => t,
        }
    })
}

/// Whether a key is a list (made of members, or worked out a member at a time): a rule keyed by
/// lists works its member at it out as at one value (`rule_at_list`), whatever its members are.
/// (Not `is_list_value`, which looks at every member: a recurrence reads a list's tails once
/// each.)
fn list_key(v: &V) -> bool {
    matches!(v, V::List(_) | V::Gen(..))
}

/// The members of a set of a few values, each one value (`2 | 3`, `"a" | Red`).
fn few_values(set: &V) -> Option<Vec<V>> {
    match set {
        V::Val(_) => Some(vec![set.clone()]),
        V::Union(xs) if xs.len() <= 64 && xs.iter().all(|x| matches!(x, V::Val(_))) => Some(xs.to_vec()),
        V::Num(ns) => ns
            .members(64)
            .map(|ms| ms.into_iter().map(|n| V::Val(Value::Num(Rc::new(n)))).collect()),
        _ => None,
    }
}

/// The least key of a rule whose keys are every whole number from it on (`Nat`: 0), up to its
/// greatest if it has one; `None` for any other set of keys.
fn whole_from(keys: &V) -> Option<crate::value::Rat> {
    use std::ops::Bound::Included;
    match keys {
        V::Ty(d) => crate::Cx::whole_from(d).map(|f| crate::value::Rat::from_integer(f.into())),
        V::Num(ns) => match ns.one_interval() {
            Some((Included(lo), _, true)) if lo.is_integer() => Some(lo.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// How a rule reads its own members, as written (`RuleReads` in the library): for each read at
/// its key less a whole number written there (`fib[n - 2]`: 2), or, for a key that is a list,
/// at the list less that many of its first members (`monitor[rest]` with `[x, ..rest]` the
/// key taken apart: 1; `monitor[steps[2..]]`: 2), that number, and whether it reads them any
/// other way (`fib` named anywhere else). `name` is the rule's key (`n`); a name an arm of a
/// `match` on the key gives the whole of what it matched (`m => fib[m - 1]`) stands for the
/// key too, and a name an arm gives the rest of it after some members (`[x, ..rest]`) is that
/// list less them. `owner` is the definition that holds the rule.
///
/// Only the evaluator's cost rests on it (it works members out from the least key up when
/// `postlude.folds` says so, which changes no member), so a name that hides the key and
/// is read as one is at worst a fold that costs more; the Rust reads the same fact from the
/// steps the rule lowers to (`Cx::asks_back`).
pub(crate) fn rule_reads_written(body: &ast::Expr, key: &ast::Pattern, owner: &str) -> (Vec<i128>, bool) {
    use ast::PatternKind as P;
    // the names that stand for the key, and those that stand for its rest after some members
    let mut keys: Vec<String> = Vec::new();
    let mut tails: Vec<(String, i128)> = Vec::new();
    fn whole_name(p: &ast::Pattern) -> Option<&ast::Name> {
        match &p.kind {
            P::Name(m) => Some(m),
            P::Within { pattern, .. } => whole_name(pattern),
            _ => None,
        }
    }
    fn list_tail(p: &ast::Pattern) -> Option<(&ast::Name, i128)> {
        match &p.kind {
            P::List { items, rest: Some(r) } => whole_name(r).map(|r| (r, items.len() as i128)),
            P::Within { pattern, .. } => list_tail(pattern),
            _ => None,
        }
    }
    if let Some(n) = whole_name(key) {
        keys.push(n.name.to_string());
    }
    if let Some((r, c)) = list_tail(key) {
        tails.push((r.name.to_string(), c));
    }
    loop {
        let before = keys.len() + tails.len();
        body.each(&mut |e| {
            let ast::ExprKind::Match { subject, arms } = &e.kind else { return };
            let ast::ExprKind::Name(s) = &subject.kind else { return };
            if !keys.iter().any(|q| *q == s.name) {
                return;
            }
            for a in arms {
                if let Some(m) = whole_name(&a.pattern) {
                    if !keys.iter().any(|q| *q == m.name) {
                        keys.push(m.name.to_string());
                    }
                }
                if let Some((r, c)) = list_tail(&a.pattern) {
                    if !tails.iter().any(|(t, _)| *t == r.name) {
                        tails.push((r.name.to_string(), c));
                    }
                }
            }
        });
        if keys.len() + tails.len() == before {
            break;
        }
    }
    let (mut back, mut named, mut read) = (Vec::new(), 0usize, 0usize);
    body.each(&mut |e| match &e.kind {
        ast::ExprKind::Name(n) | ast::ExprKind::Outer { name: n, .. } if n.name == owner => named += 1,
        ast::ExprKind::Index { base, index } if matches!(&base.kind, ast::ExprKind::Name(b) if b.name == owner) => {
            let c = match &index.kind {
                // `fib[n - 2]`
                ast::ExprKind::Binary { op: ast::BinOp::Sub, left, right, .. } => match (&left.kind, &right.kind) {
                    (ast::ExprKind::Name(k), ast::ExprKind::Number(c)) if keys.iter().any(|q| *q == k.name) && c.suffix.is_none() => {
                        c.text.replace('_', "").parse::<i128>().ok()
                    }
                    _ => None,
                },
                // `monitor[rest]`
                ast::ExprKind::Name(r) => tails.iter().find(|(t, _)| *t == r.name).map(|(_, c)| *c),
                // `monitor[steps[2..]]`
                ast::ExprKind::Slice { base: list, from: Some(from), to: None } => match (&list.kind, &from.kind) {
                    (ast::ExprKind::Name(k), ast::ExprKind::Number(c)) if keys.iter().any(|q| *q == k.name) && c.suffix.is_none() => {
                        c.text.replace('_', "").parse::<i128>().ok()
                    }
                    _ => None,
                },
                _ => None,
            };
            if let Some(c) = c.filter(|c| *c > 0) {
                back.push(c);
                read += 1;
            }
        }
        _ => {}
    });
    back.sort_unstable();
    back.dedup();
    (back, named > read)
}

/// The rule of a struct that is a rule and nothing else (no field written), when it is one.
pub(crate) fn rule_only(sv: &StructV) -> Option<Rc<RuleV>> {
    match sv.pieces.as_slice() {
        [Piece::Rule(r)] => Some(r.clone()),
        _ => None,
    }
}

/// Whether `v` is one value known while compiling: a number, a text, a Bool, an id, or a list
/// of such values.
fn one_known(v: &V) -> bool {
    match v {
        V::Val(_) => true,
        V::List(l) => l.items.iter().all(one_known) && l.tail.as_ref().is_none_or(|t| one_known(t)),
        _ => false,
    }
}

impl Ev {
    /// The names and the values of the map a struct that is only a rule is, when its names
    /// arrive: the rule's names, and what it says of any of them (worked out with `k` any of
    /// its names). `None` when what it says mentions a struct (a rule that mentions itself).
    ///
    /// What nothing decides is an input, as for a field (`field_is_given`): a rule whose value
    /// is a set nothing narrows (`prices[k: Str]: F64`) is a map whose names and values arrive.
    /// A rule whose value is worked out is a member at each key, so `None`: one that reads its
    /// key or a name given around it (a field of the braces, a member walked, a name a
    /// pattern made: `take[n: Nat]: …` reading `n`, `twice[n: Int]: cents * n` reading
    /// `cents`), and one whose value is one value (`take[_: Nat]: []`).
    pub(crate) fn rule_map_sets(&mut self, sv: &Rc<StructV>) -> R<Option<(V, V)>> {
        let Some(r) = rule_only(sv) else { return Ok(None) };
        if r.name.is_empty() {
            return Ok(None);
        }
        // (a definition of the program or the library, `Int32`, `F64`, decides nothing: it is
        // a set, or one value, which the value below shows)
        for n in super::strict::free_names(r.value.get()) {
            if n == r.name {
                return Ok(None);
            }
            let name = ast::Name { name: graph_syntax::book::Sym::new(&n), span: r.span };
            if !matches!(self.meaning(&name, &r.env, 0), super::eval::Meaning::Def { .. } | super::eval::Meaning::Outside) {
                return Ok(None);
            }
        }
        let mut m = Locals::default();
        m.insert(graph_syntax::book::Sym::new(&r.name), r.names.clone());
        let env2 = push(&r.env, Frame::Local(m));
        let v = self.eval(r.value.get(), &env2)?;
        let v = match v {
            V::Lazy(i) => self.resolve_lazy(i)?.unwrap_or(V::Lazy(i)),
            other => other,
        };
        fn plain(v: &V) -> bool {
            match v {
                V::Struct(_) | V::Lazy(_) | V::Map(_) => false,
                V::Union(xs) | V::Inter(xs) => xs.iter().all(plain),
                _ => true,
            }
        }
        if !plain(&v) || one_known(&v) {
            return Ok(None);
        }
        Ok(Some((r.names.clone(), v)))
    }
}

/// Whether `v` is a set of names a rule is about: texts, not a list of them and not one that
/// can be listed (`Str`, a regex, `Str: r"…"`), narrowed by anything that leaves texts
/// with no end (`Str: != "x": != "y"`, every text but these; `Str: .len > 3`).
fn names_that_cannot_be_listed(v: &V) -> bool {
    fn texts(v: &V) -> bool {
        match v {
            V::Ty(d) => matches!(**d, crate::value::Desc::Str),
            V::Regex(_) => true,
            V::Inter(xs) => xs.iter().any(texts),
            _ => false,
        }
    }
    // what may narrow a set of texts that cannot be listed and leave one: a comparison with
    // a text other than `==` (which leaves one text), or a test with its subject left out
    fn narrows(v: &V) -> bool {
        match v {
            V::Cmp(op, x) => {
                !matches!(op, ast::Compare::Eq) && matches!(&**x, V::Val(Value::Str(_)))
            }
            V::Sect(_) => true,
            V::Inter(xs) => xs.iter().all(|x| texts(x) || narrows(x)),
            _ => false,
        }
    }
    match v {
        V::Inter(xs) => texts(v) && xs.iter().all(|x| texts(x) || narrows(x)),
        _ => texts(v),
    }
}
