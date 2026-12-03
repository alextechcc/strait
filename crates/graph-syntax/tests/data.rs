//! The parser's tree as the prelude's syntax forms (`graph_syntax::book::data`), and back,
//! on every `.graph` file of the repository and every ```graph block of the book: the
//! conversion is total (every node of every program has a form), and what the parser knows
//! (each node's kind, its place, the names and texts written) comes back the same from the
//! data. A text the parser refuses is a file with no statements and the parser's error.

use graph_syntax::book::data::{file_program, text_data, Data};
use graph_syntax::book::*;
use proc_macro2::Span;
use std::fmt::Write;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut es: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    es.sort();
    for p in es {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        if p.is_dir() {
            files(&p, ext, out);
        } else if p.extension().is_some_and(|e| e == ext) {
            out.push(p);
        }
    }
}

/// Every program text of the repository: its `.graph` files and the book's ```graph blocks,
/// each with where it is.
fn texts() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut gs = Vec::new();
    files(&root(), "graph", &mut gs);
    for g in gs {
        out.push((g.display().to_string(), std::fs::read_to_string(&g).unwrap()));
    }
    let mut mds = Vec::new();
    files(&root().join("book/src"), "md", &mut mds);
    for md in mds {
        let text = std::fs::read_to_string(&md).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            if lines[i].trim() == "```graph" {
                let indent = lines[i].len() - lines[i].trim_start().len();
                let start = i + 1;
                let mut j = start;
                while j < lines.len() && lines[j].trim() != "```" {
                    j += 1;
                }
                let body: String =
                    lines[start..j].iter().map(|l| format!("{}\n", l.get(indent..).unwrap_or(l.trim_start()))).collect();
                out.push((format!("{}:{}", md.display(), start + 1), body));
                i = j;
            }
            i += 1;
        }
    }
    out
}

fn at(s: Span) -> String {
    let (a, b) = (s.start(), s.end());
    format!("{}:{}-{}:{}", a.line, a.column, b.line, b.column)
}

/// What the parser knows of a program, one line per node, in order: its kind, its place and
/// what is written in it.
struct Facts(String);

impl Facts {
    fn line(&mut self, kind: &str, span: Span, more: &str) {
        let _ = writeln!(self.0, "{kind} {} {more}", at(span));
    }
    fn name(&mut self, n: &Name) {
        self.line("name", n.span, &n.name);
    }
    fn item(&mut self, it: &Item) {
        match it {
            Item::Statement(s) => self.statement(s),
            Item::Include(i) => {
                self.line("include", i.span, &format!("{:?} at {}", i.file, at(i.file_span)));
                for (f, s) in &i.more {
                    self.line("more", *s, f);
                }
                if let Some(n) = &i.as_name {
                    self.name(n);
                }
            }
            Item::ExternType(x) => {
                self.line("extern-type", x.span, "");
                self.name(&x.name);
                if let Some(p) = &x.path {
                    self.line("rust", p.span, &p.text);
                }
            }
            Item::ExternRustFn(x) => {
                self.line("extern-fn", x.span, "");
                self.name(&x.name);
                for e in &x.inputs {
                    self.expr(e);
                }
                self.expr(&x.output);
                if let Some(p) = &x.path {
                    self.line("rust", p.span, &p.text);
                }
            }
            Item::Scope(_) => self.0.push_str("scope\n"),
        }
    }
    fn statement(&mut self, s: &Statement) {
        self.line("statement", s.span, &format!("{:?}", s.doc));
        match &s.left {
            Left::Pattern(p) => {
                self.0.push_str("left-pattern\n");
                self.pattern(p)
            }
            Left::Condition(e) => {
                self.0.push_str("left-condition\n");
                self.expr(e)
            }
        }
        self.expr(&s.right);
    }
    fn pattern(&mut self, p: &Pattern) {
        match &p.kind {
            PatternKind::Name(n) => {
                self.line("p-name", p.span, "");
                self.name(n)
            }
            PatternKind::Any => self.line("p-any", p.span, ""),
            PatternKind::Within { pattern, set } => {
                self.line("p-within", p.span, "");
                self.pattern(pattern);
                self.expr(set);
            }
            PatternKind::List { items, rest } => {
                self.line("p-list", p.span, &format!("{} rest {}", items.len(), rest.is_some()));
                items.iter().for_each(|i| self.pattern(i));
                if let Some(r) = rest {
                    self.pattern(r);
                }
            }
            PatternKind::Seq { parts } => {
                self.line("p-seq", p.span, "");
                for pt in parts {
                    self.0.push_str(if pt.is_spread() { "spread\n" } else { "one\n" });
                    self.pattern(pt.inner());
                }
            }
            PatternKind::Struct { fields } => {
                self.line("p-struct", p.span, "");
                for f in fields {
                    self.line("p-field", f.span, "");
                    self.name(&f.field);
                    self.pattern(&f.pattern);
                }
            }
            PatternKind::Test(e) => {
                self.line("p-test", p.span, "");
                self.expr(e)
            }
        }
    }
    fn expr(&mut self, e: &Expr) {
        let sp = e.span;
        match &e.kind {
            ExprKind::Number(n) => {
                self.line("number", sp, &n.text);
                if let Some(s) = &n.suffix {
                    self.name(s);
                }
            }
            ExprKind::Text(t) => self.line("text", sp, &format!("{t:?}")),
            ExprKind::Regex(t) => self.line("regex", sp, &format!("{t:?}")),
            ExprKind::Bool(b) => self.line("bool", sp, &b.to_string()),
            ExprKind::Name(n) => {
                self.line("e-name", sp, "");
                self.name(n)
            }
            ExprKind::Outer { name, up } => {
                self.line("outer", sp, &up.to_string());
                self.name(name)
            }
            ExprKind::Any => self.line("any", sp, ""),
            ExprKind::Never => self.line("never", sp, ""),
            ExprKind::Id { shown, field } => self.line("id", sp, &format!("{shown:?} {field:?}")),
            ExprKind::FieldName(n) => {
                self.line("field-name", sp, "");
                self.name(n)
            }
            ExprKind::Field { base, name } => {
                self.line("field", sp, "");
                self.expr(base);
                self.name(name);
            }
            ExprKind::Index { base, index } => {
                self.line("index", sp, "");
                self.expr(base);
                self.expr(index);
            }
            ExprKind::Slice { base, from, to } => {
                self.line("slice", sp, &format!("{} {}", from.is_some(), to.is_some()));
                self.expr(base);
                for x in [from, to].into_iter().flatten() {
                    self.expr(x);
                }
            }
            ExprKind::Range { from, to } => {
                self.line("range", sp, &to.is_some().to_string());
                self.expr(from);
                if let Some(t) = to {
                    self.expr(t);
                }
            }
            ExprKind::Neg(x) => {
                self.line("neg", sp, "");
                self.expr(x)
            }
            ExprKind::Not(x) => {
                self.line("not", sp, "");
                self.expr(x)
            }
            ExprKind::In(x) => {
                self.line("in", sp, "");
                self.expr(x)
            }
            ExprKind::Bound { op, op_span, value } => {
                let o = op_span.start();
                self.line("bound", sp, &format!("{} from {}:{}", op.text(), o.line, o.column));
                self.expr(value)
            }
            ExprKind::Section(x) => {
                self.line("section", sp, "");
                self.expr(x)
            }
            ExprKind::Subject => self.line("subject", sp, ""),
            ExprKind::Is { value, pattern } => {
                self.line("is", sp, "");
                self.expr(value);
                self.pattern(pattern);
            }
            ExprKind::Binary { op, op_span, left, right } => {
                self.line("binary", sp, &format!("{} at {}", op.text(), at(*op_span)));
                self.expr(left);
                self.expr(right);
            }
            ExprKind::List { items, rest } => {
                self.line("list", sp, &format!("{} rest {}", items.len(), rest.is_some()));
                items.iter().for_each(|i| self.expr(i));
                if let Some(r) = rest {
                    self.expr(r);
                }
            }
            ExprKind::Concat { parts, walk } => {
                self.line("concat", sp, "");
                for pt in parts {
                    self.0.push_str(if pt.is_spread() { "spread\n" } else { "one\n" });
                    self.expr(pt.inner());
                }
                // what it is short for, made from the parts
                let _ = writeln!(self.0, "walk {walk}");
            }
            ExprKind::Repeat { group, count } => {
                self.line("repeat", sp, "");
                self.expr(group);
                self.expr(count);
            }
            ExprKind::Struct { entries } => {
                self.line("struct", sp, "");
                for en in entries {
                    match en {
                        Entry::Statement(s) => self.statement(s),
                        Entry::Copy { from, span } => {
                            self.line("copy", *span, "");
                            self.expr(from);
                        }
                        Entry::Rule(r) => {
                            self.line("rule", r.span, &format!("{} {:?}", r.after_name, r.doc));
                            self.pattern(&r.key);
                            self.expr(&r.value);
                        }
                    }
                }
            }
            ExprKind::ListFor(f) | ExprKind::StructFor(f) => {
                let k = if matches!(e.kind, ExprKind::StructFor(_)) { "struct-for" } else { "list-for" };
                self.line(k, sp, &f.fields.to_string());
                self.expr(&f.body);
                for c in &f.clauses {
                    self.line("clause", c.span, &format!("{} {}", c.fields, c.member.is_some()));
                    self.pattern(&c.pattern);
                    self.expr(&c.list);
                    if let Some(m) = &c.member {
                        self.pattern(m);
                    }
                }
            }
            ExprKind::Match { subject, arms } => {
                self.line("match", sp, "");
                self.expr(subject);
                for a in arms {
                    self.line("arm", a.span, "");
                    self.pattern(&a.pattern);
                    self.expr(&a.result);
                }
            }
        }
    }
}

fn facts(p: &Program) -> String {
    let mut f = Facts(String::new());
    let _ = writeln!(f.0, "doc {:?}", p.doc);
    for s in &p.silences {
        let _ = writeln!(f.0, "silence {:?} line {} at {} alone {}", s.ids, s.line, at(s.at), s.alone);
    }
    for it in &p.items {
        f.item(it);
    }
    f.0
}

/// The first line where two texts differ, with a few around it.
fn first_difference(a: &str, b: &str) -> String {
    let (la, lb): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    let i = la.iter().zip(&lb).position(|(x, y)| x != y).unwrap_or(la.len().min(lb.len()));
    let from = i.saturating_sub(3);
    format!(
        "parser:\n{}\nfrom the data:\n{}",
        la[from..(i + 3).min(la.len())].join("\n"),
        lb[from..(i + 3).min(lb.len())].join("\n")
    )
}

#[test]
fn every_program_of_the_repository_converts_and_comes_back() {
    let texts = texts();
    assert!(texts.len() > 250, "only {} texts", texts.len());
    let (mut programs, mut refused, mut nodes) = (0, 0, 0usize);
    for (where_, text) in &texts {
        let data = text_data(text, where_).unwrap_or_else(|e| panic!("{where_}: no data: {e}"));
        // the data, written in the language, is one expression
        let written = data.text();
        if let Err(e) = parse_expr_str(&written) {
            panic!("{where_}: the data written out does not parse: {e}\n{}", &written[..written.len().min(2000)]);
        }
        let Data::List(errors) = data.get("errors").unwrap() else { panic!() };
        match parse_program_str(text) {
            Ok(p) => {
                programs += 1;
                assert!(errors.is_empty());
                let back = file_program(&data).unwrap_or_else(|e| panic!("{where_}: the data is no program: {e}"));
                let (a, b) = (facts(&p), facts(&back));
                assert!(a == b, "{where_}: the data does not say what the parser read\n{}", first_difference(&a, &b));
                nodes += a.lines().count();
            }
            Err(e) => {
                refused += 1;
                // no statements, and the parser's error with its place
                assert_eq!(errors.len(), 1, "{where_}");
                let d = &errors[0];
                assert_eq!(d.get("code"), Some(&Data::Text(e.code.to_string())), "{where_}");
                assert_eq!(d.get("message"), Some(&Data::Text(e.message.clone())), "{where_}");
                let (s, t) = (e.at.start(), e.at.end());
                let place = Data::Place(
                    graph_syntax::book::data::Pos { line: s.line as u32, col: s.column as u32 + 1 },
                    graph_syntax::book::data::Pos { line: t.line as u32, col: t.column as u32 + 1 },
                );
                assert_eq!(d.get("place"), Some(&place), "{where_}");
                assert_eq!(data.get("statements"), Some(&Data::List(vec![])), "{where_}");
            }
        }
    }
    assert!(programs > 250 && nodes > 50_000, "{programs} programs, {nodes} nodes");
    eprintln!("{programs} programs ({nodes} facts), {refused} texts the parser refuses");
}

/// Places are counted from their statement's `at` (decided D): a statement moved down by a
/// line, or with another statement written before it, is the same data but for its `at`.
#[test]
fn a_statement_moved_is_the_same_data_but_for_its_at() {
    let one = text_data("a: { x: 1 + 2, y: [x, ..xs] };\n", "f.graph").unwrap();
    let two = text_data("b: 0;\n\n   a: { x: 1 + 2, y: [x, ..xs] };\n", "f.graph").unwrap();
    let st = |d: &Data, i: usize| {
        let Some(Data::List(xs)) = d.get("statements") else { panic!() };
        xs[i].clone()
    };
    let (a, b) = (st(&one, 0), st(&two, 1));
    assert_ne!(a.get("at"), b.get("at"));
    assert_eq!(a.get("at"), Some(&Data::Pos(graph_syntax::book::data::Pos { line: 1, col: 1 })));
    assert_eq!(b.get("at"), Some(&Data::Pos(graph_syntax::book::data::Pos { line: 3, col: 4 })));
    for f in ["left", "right", "doc", "place"] {
        assert_eq!(a.get(f), b.get(f), "{f}");
    }
}

/// The data written in the language: each node its form narrowed with its fields.
#[test]
fn the_data_written_out() {
    let d = text_data("n: a + 1;", "f.graph").unwrap();
    let Some(Data::List(xs)) = d.get("statements") else { panic!() };
    assert_eq!(
        xs[0].text(),
        "SyntaxStatement: { at: { line: 1, col: 1 }, \
         left: SyntaxName: { name: \"n\", place: { lo: { line: 0, col: 0 }, hi: { line: 0, col: 1 } } }, \
         right: SyntaxOp: { op: \"+\", \
         left: SyntaxName: { name: \"a\", place: { lo: { line: 0, col: 3 }, hi: { line: 0, col: 4 } } }, \
         right: SyntaxNumeral: { text: \"1\", suffix: None, place: { lo: { line: 0, col: 7 }, hi: { line: 0, col: 8 } } }, \
         op_place: { lo: { line: 0, col: 5 }, hi: { line: 0, col: 6 } }, \
         place: { lo: { line: 0, col: 3 }, hi: { line: 0, col: 8 } } }, \
         doc: None, place: { lo: { line: 0, col: 0 }, hi: { line: 0, col: 8 } } }"
    );
}
