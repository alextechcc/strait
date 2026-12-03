//! A program's tree written as bytes, and read back: how the library's text is read once, when
//! the compiler is built, rather than by every process that compiles a program (the
//! compiler's `build.rs` packs the library's tree; `graph_compiler::book::library` unpacks
//! it). It is the tree the parser gives, node for node and place for place: a test packs the
//! tree parsed while running and compares the bytes (`graph-compiler`'s
//! `the_packed_library_is_the_library_read`).
//!
//! **Places.** A span is written as where it starts and ends in the text, in chars from the
//! text's start, worked out from its line and column. Read back, the text is given to the
//! tokenizer as one raw text literal, `r#"…"#`, which puts the whole text in its map of
//! places in one step, and each span is a part of that literal (`Literal::subspan`): so
//! every span is at the line and column it was read at, and its `source_text` is the text
//! written there. (Two things differ from a tree parsed while running, and nothing reads
//! them: the byte a span starts at counts the literal's opening `r#"` (on the text's first
//! line, which holds only a `//!` line in the library, never a node), and the code of a
//! hole of a text (`f"{a + 1}"`), which the parser reads as tokens of a text of its own laid
//! out to the hole's lines and columns, is here a part of the one text, at those lines and
//! columns.)
//!
//! A tree with something this file does not write (an `extern` item with a Rust path, a
//! part of a program, a span on the first line) is not packed: `pack` gives `None`, and the
//! text is read as before.

use super::ast::*;
use proc_macro2::{Literal, Span, TokenStream, TokenTree};

/// The tree `p` of the text `text` as bytes, or `None` when it holds what is not written.
pub fn pack(p: &Program, text: &str) -> Option<Vec<u8>> {
    let mut w = Writer { out: Vec::new(), lines: line_starts(text), ok: true };
    w.program(p);
    w.ok.then_some(w.out)
}

/// The tree `pack` wrote of the text `text`, with its places in `text` (a new entry of the
/// tokenizer's map of places: call it once for a text in a thread). `None` when the bytes
/// are not a tree of that text.
pub fn unpack(bytes: &[u8], text: &str) -> Option<Program> {
    // the fewest `#`s that no `"` in the text is followed by
    let mut hashes = 1;
    while text.contains(&format!("\"{}", "#".repeat(hashes))) {
        hashes += 1;
    }
    let h = "#".repeat(hashes);
    let ts: TokenStream = format!("r{h}\"{text}\"{h}").parse().ok()?;
    let lit = match ts.into_iter().next()? {
        TokenTree::Literal(l) => l,
        _ => return None,
    };
    let mut r = Reader { bytes, at: 0, lit, start: hashes + 2 };
    let p = r.program()?;
    (r.at == bytes.len()).then_some(p)
}

/// The char each line of `text` starts at.
fn line_starts(text: &str) -> Vec<usize> {
    let mut out = vec![0];
    for (i, c) in text.chars().enumerate() {
        if c == '\n' {
            out.push(i + 1);
        }
    }
    out
}

struct Writer {
    out: Vec<u8>,
    lines: Vec<usize>,
    ok: bool,
}

impl Writer {
    fn n(&mut self, mut x: usize) {
        loop {
            let b = (x & 0x7f) as u8;
            x >>= 7;
            if x == 0 {
                self.out.push(b);
                return;
            }
            self.out.push(b | 0x80);
        }
    }
    fn b(&mut self, x: bool) {
        self.out.push(x as u8);
    }
    fn s(&mut self, x: &str) {
        self.n(x.len());
        self.out.extend_from_slice(x.as_bytes());
    }
    fn os(&mut self, x: &Option<String>) {
        match x {
            None => self.n(0),
            Some(s) => {
                self.n(1);
                self.s(s);
            }
        }
    }
    /// A span: 0 for a place of no token (`Span::call_site`), else where it starts, plus one,
    /// and how many chars it covers.
    fn sp(&mut self, sp: Span) {
        if format!("{sp:?}") == "bytes(0..0)" {
            self.n(0);
            return;
        }
        let (a, b) = (sp.start(), sp.end());
        // (the first line is where the literal's `r#"` is when read back)
        if a.line < 2 || b.line < a.line {
            self.ok = false;
            self.n(0);
            return;
        }
        let at = |l: usize, c: usize, lines: &[usize]| lines.get(l - 1).map(|s| s + c);
        match (at(a.line, a.column, &self.lines), at(b.line, b.column, &self.lines)) {
            (Some(lo), Some(hi)) if hi >= lo => {
                self.n(lo + 1);
                self.n(hi - lo);
            }
            _ => {
                self.ok = false;
                self.n(0);
            }
        }
    }
    fn name(&mut self, x: &Name) {
        self.s(&x.name);
        self.sp(x.span);
    }
    fn oname(&mut self, x: &Option<Name>) {
        match x {
            None => self.n(0),
            Some(n) => {
                self.n(1);
                self.name(n);
            }
        }
    }
    fn program(&mut self, p: &Program) {
        if !p.parts.is_empty() {
            self.ok = false;
        }
        self.n(p.items.len());
        for it in &p.items {
            self.item(it);
        }
        self.os(&p.doc);
        self.n(p.silences.len());
        for s in &p.silences {
            self.n(s.ids.len());
            for id in &s.ids {
                self.s(id);
            }
            self.n(s.line);
            self.sp(s.at);
            self.b(s.alone);
        }
    }
    fn item(&mut self, it: &Item) {
        match it {
            Item::Statement(s) => {
                self.n(0);
                self.statement(s);
            }
            Item::Include(i) => {
                self.n(1);
                self.s(&i.file);
                self.sp(i.file_span);
                self.n(i.more.len());
                for (f, sp) in &i.more {
                    self.s(f);
                    self.sp(*sp);
                }
                self.oname(&i.as_name);
                self.sp(i.span);
            }
            Item::ExternType(_) | Item::ExternRustFn(_) | Item::Scope(_) => {
                self.ok = false;
            }
        }
    }
    fn statement(&mut self, s: &Statement) {
        match &s.left {
            Left::Pattern(p) => {
                self.n(0);
                self.pattern(p);
            }
            Left::Condition(e) => {
                self.n(1);
                self.expr(e);
            }
        }
        self.expr(&s.right);
        self.sp(s.span);
        self.os(&s.doc);
    }
    fn pattern(&mut self, p: &Pattern) {
        match &p.kind {
            PatternKind::Name(n) => {
                self.n(0);
                self.name(n);
            }
            PatternKind::Any => self.n(1),
            PatternKind::Within { pattern, set } => {
                self.n(2);
                self.pattern(pattern);
                self.expr(set);
            }
            PatternKind::List { items, rest } => {
                self.n(3);
                self.n(items.len());
                for x in items {
                    self.pattern(x);
                }
                match rest {
                    None => self.n(0),
                    Some(r) => {
                        self.n(1);
                        self.pattern(r);
                    }
                }
            }
            PatternKind::Seq { parts } => {
                self.n(4);
                self.n(parts.len());
                for x in parts {
                    self.b(x.is_spread());
                    self.pattern(x.inner());
                }
            }
            PatternKind::Struct { fields } => {
                self.n(5);
                self.n(fields.len());
                for f in fields {
                    self.name(&f.field);
                    self.pattern(&f.pattern);
                    self.sp(f.span);
                }
            }
            PatternKind::Test(e) => {
                self.n(6);
                self.expr(e);
            }
        }
        self.sp(p.span);
    }
    fn oexpr(&mut self, e: &Option<Box<Expr>>) {
        match e {
            None => self.n(0),
            Some(e) => {
                self.n(1);
                self.expr(e);
            }
        }
    }
    fn compare(&mut self, c: Compare) {
        self.n(match c {
            Compare::Eq => 0,
            Compare::Ne => 1,
            Compare::Lt => 2,
            Compare::Le => 3,
            Compare::Gt => 4,
            Compare::Ge => 5,
        });
    }
    fn for_(&mut self, f: &For) {
        self.expr(&f.body);
        self.b(f.fields);
        self.n(f.clauses.len());
        for c in &f.clauses {
            self.pattern(&c.pattern);
            self.expr(&c.list);
            self.sp(c.span);
            self.b(c.fields);
            match &c.member {
                None => self.n(0),
                Some(m) => {
                    self.n(1);
                    self.pattern(m);
                }
            }
        }
    }
    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Number(n) => {
                self.n(0);
                self.s(&n.text);
                self.oname(&n.suffix);
            }
            ExprKind::Text(t) => {
                self.n(1);
                self.s(t);
            }
            ExprKind::Regex(t) => {
                self.n(2);
                self.s(t);
            }
            ExprKind::Bool(b) => {
                self.n(3);
                self.b(*b);
            }
            ExprKind::Name(n) => {
                self.n(4);
                self.name(n);
            }
            ExprKind::Outer { name, up } => {
                self.n(5);
                self.name(name);
                self.n(*up as usize);
            }
            ExprKind::Any => self.n(6),
            ExprKind::Never => self.n(7),
            ExprKind::Id { shown, field } => {
                self.n(8);
                self.os(shown);
                self.os(field);
            }
            ExprKind::FieldName(n) => {
                self.n(9);
                self.name(n);
            }
            ExprKind::Field { base, name } => {
                self.n(10);
                self.expr(base);
                self.name(name);
            }
            ExprKind::Index { base, index } => {
                self.n(11);
                self.expr(base);
                self.expr(index);
            }
            ExprKind::Slice { base, from, to } => {
                self.n(12);
                self.expr(base);
                self.oexpr(from);
                self.oexpr(to);
            }
            ExprKind::Range { from, to } => {
                self.n(13);
                self.expr(from);
                self.oexpr(to);
            }
            ExprKind::Neg(x) => {
                self.n(14);
                self.expr(x);
            }
            ExprKind::Not(x) => {
                self.n(15);
                self.expr(x);
            }
            ExprKind::Bound { op, op_span, value } => {
                self.n(16);
                self.compare(*op);
                self.sp(*op_span);
                self.expr(value);
            }
            ExprKind::In(x) => {
                self.n(17);
                self.expr(x);
            }
            ExprKind::Section(x) => {
                self.n(18);
                self.expr(x);
            }
            ExprKind::Subject => self.n(19),
            ExprKind::Is { value, pattern } => {
                self.n(20);
                self.expr(value);
                self.pattern(pattern);
            }
            ExprKind::Binary { op, op_span, left, right } => {
                self.n(21);
                match op {
                    BinOp::Add => self.n(0),
                    BinOp::Sub => self.n(1),
                    BinOp::Mul => self.n(2),
                    BinOp::Div => self.n(3),
                    BinOp::Rem => self.n(4),
                    BinOp::Compare(c) => {
                        self.n(5);
                        self.compare(*c);
                    }
                    BinOp::And => self.n(6),
                    BinOp::Or => self.n(7),
                    BinOp::Both => self.n(8),
                    BinOp::Either => self.n(9),
                    BinOp::Otherwise => self.n(10),
                }
                self.sp(*op_span);
                self.expr(left);
                self.expr(right);
            }
            ExprKind::List { items, rest } => {
                self.n(22);
                self.n(items.len());
                for x in items {
                    self.expr(x);
                }
                self.oexpr(rest);
            }
            ExprKind::Concat { parts, walk } => {
                self.n(23);
                self.n(parts.len());
                for x in parts {
                    self.b(x.is_spread());
                    self.expr(x.inner());
                }
                self.expr(walk);
            }
            ExprKind::Repeat { group, count } => {
                self.n(24);
                self.expr(group);
                self.expr(count);
            }
            ExprKind::Struct { entries } => {
                self.n(25);
                self.n(entries.len());
                for x in entries {
                    match x {
                        Entry::Statement(s) => {
                            self.n(0);
                            self.statement(s);
                        }
                        Entry::Copy { from, span } => {
                            self.n(1);
                            self.expr(from);
                            self.sp(*span);
                        }
                        Entry::Rule(r) => {
                            self.n(2);
                            self.pattern(&r.key);
                            self.expr(&r.value);
                            self.sp(r.span);
                            self.os(&r.doc);
                            self.b(r.after_name);
                        }
                    }
                }
            }
            ExprKind::ListFor(f) => {
                self.n(26);
                self.for_(f);
            }
            ExprKind::StructFor(f) => {
                self.n(27);
                self.for_(f);
            }
            ExprKind::Match { subject, arms } => {
                self.n(28);
                self.expr(subject);
                self.n(arms.len());
                for a in arms {
                    self.pattern(&a.pattern);
                    self.expr(&a.result);
                    self.sp(a.span);
                }
            }
        }
        self.sp(e.span);
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    lit: Literal,
    /// The char of the literal the text begins at (after its `r#"`).
    start: usize,
}

impl Reader<'_> {
    fn n(&mut self) -> Option<usize> {
        let mut x = 0usize;
        let mut shift = 0;
        loop {
            let b = *self.bytes.get(self.at)?;
            self.at += 1;
            x |= ((b & 0x7f) as usize) << shift;
            if b & 0x80 == 0 {
                return Some(x);
            }
            shift += 7;
        }
    }
    fn b(&mut self) -> Option<bool> {
        Some(self.n()? != 0)
    }
    fn s(&mut self) -> Option<String> {
        let len = self.n()?;
        let bytes = self.bytes.get(self.at..self.at + len)?;
        self.at += len;
        String::from_utf8(bytes.to_vec()).ok()
    }
    fn os(&mut self) -> Option<Option<String>> {
        Some(match self.n()? {
            0 => None,
            _ => Some(self.s()?),
        })
    }
    fn sp(&mut self) -> Option<Span> {
        let lo = self.n()?;
        if lo == 0 {
            return Some(Span::call_site());
        }
        let len = self.n()?;
        let a = self.start + lo - 1;
        self.lit.subspan(a..a + len)
    }
    fn name(&mut self) -> Option<Name> {
        Some(Name { name: self.s()?, span: self.sp()? })
    }
    fn oname(&mut self) -> Option<Option<Name>> {
        Some(match self.n()? {
            0 => None,
            _ => Some(self.name()?),
        })
    }
    fn program(&mut self) -> Option<Program> {
        let n = self.n()?;
        let mut items = Vec::with_capacity(n);
        for _ in 0..n {
            items.push(self.item()?);
        }
        let doc = self.os()?;
        let n = self.n()?;
        let mut silences = Vec::with_capacity(n);
        for _ in 0..n {
            let k = self.n()?;
            let mut ids = Vec::with_capacity(k);
            for _ in 0..k {
                ids.push(self.s()?);
            }
            silences.push(Silence { ids, line: self.n()?, at: self.sp()?, alone: self.b()? });
        }
        Some(Program { items, doc, silences, parts: Vec::new() })
    }
    fn item(&mut self) -> Option<Item> {
        Some(match self.n()? {
            0 => Item::Statement(self.statement()?),
            1 => {
                let file = self.s()?;
                let file_span = self.sp()?;
                let k = self.n()?;
                let mut more = Vec::with_capacity(k);
                for _ in 0..k {
                    more.push((self.s()?, self.sp()?));
                }
                Item::Include(Include { file, file_span, more, as_name: self.oname()?, span: self.sp()? })
            }
            _ => return None,
        })
    }
    fn statement(&mut self) -> Option<Statement> {
        let left = match self.n()? {
            0 => Left::Pattern(self.pattern()?),
            1 => Left::Condition(self.expr()?),
            _ => return None,
        };
        Some(Statement { left, right: self.expr()?, span: self.sp()?, doc: self.os()? })
    }
    fn pattern(&mut self) -> Option<Pattern> {
        let kind = match self.n()? {
            0 => PatternKind::Name(self.name()?),
            1 => PatternKind::Any,
            2 => PatternKind::Within { pattern: Box::new(self.pattern()?), set: Box::new(self.expr()?) },
            3 => {
                let k = self.n()?;
                let mut items = Vec::with_capacity(k);
                for _ in 0..k {
                    items.push(self.pattern()?);
                }
                let rest = match self.n()? {
                    0 => None,
                    _ => Some(Box::new(self.pattern()?)),
                };
                PatternKind::List { items, rest }
            }
            4 => {
                let k = self.n()?;
                let mut parts = Vec::with_capacity(k);
                for _ in 0..k {
                    let spread = self.b()?;
                    let p = self.pattern()?;
                    parts.push(if spread { Part::Spread(p) } else { Part::One(p) });
                }
                PatternKind::Seq { parts }
            }
            5 => {
                let k = self.n()?;
                let mut fields = Vec::with_capacity(k);
                for _ in 0..k {
                    fields.push(FieldPattern { field: self.name()?, pattern: self.pattern()?, span: self.sp()? });
                }
                PatternKind::Struct { fields }
            }
            6 => PatternKind::Test(self.expr()?),
            _ => return None,
        };
        Some(Pattern { kind, span: self.sp()? })
    }
    fn bexpr(&mut self) -> Option<Box<Expr>> {
        Some(Box::new(self.expr()?))
    }
    fn oexpr(&mut self) -> Option<Option<Box<Expr>>> {
        Some(match self.n()? {
            0 => None,
            _ => Some(self.bexpr()?),
        })
    }
    fn compare(&mut self) -> Option<Compare> {
        Some(match self.n()? {
            0 => Compare::Eq,
            1 => Compare::Ne,
            2 => Compare::Lt,
            3 => Compare::Le,
            4 => Compare::Gt,
            5 => Compare::Ge,
            _ => return None,
        })
    }
    fn for_(&mut self) -> Option<For> {
        let body = self.bexpr()?;
        let fields = self.b()?;
        let k = self.n()?;
        let mut clauses = Vec::with_capacity(k);
        for _ in 0..k {
            let pattern = self.pattern()?;
            let list = self.expr()?;
            let span = self.sp()?;
            let fields = self.b()?;
            let member = match self.n()? {
                0 => None,
                _ => Some(self.pattern()?),
            };
            clauses.push(Clause { pattern, list, span, fields, member });
        }
        Some(For { body, fields, clauses })
    }
    fn expr(&mut self) -> Option<Expr> {
        let kind = match self.n()? {
            0 => ExprKind::Number(NumberLit { text: self.s()?, suffix: self.oname()? }),
            1 => ExprKind::Text(self.s()?),
            2 => ExprKind::Regex(self.s()?),
            3 => ExprKind::Bool(self.b()?),
            4 => ExprKind::Name(self.name()?),
            5 => ExprKind::Outer { name: self.name()?, up: self.n()? as u32 },
            6 => ExprKind::Any,
            7 => ExprKind::Never,
            8 => ExprKind::Id { shown: self.os()?, field: self.os()? },
            9 => ExprKind::FieldName(self.name()?),
            10 => ExprKind::Field { base: self.bexpr()?, name: self.name()? },
            11 => ExprKind::Index { base: self.bexpr()?, index: self.bexpr()? },
            12 => ExprKind::Slice { base: self.bexpr()?, from: self.oexpr()?, to: self.oexpr()? },
            13 => ExprKind::Range { from: self.bexpr()?, to: self.oexpr()? },
            14 => ExprKind::Neg(self.bexpr()?),
            15 => ExprKind::Not(self.bexpr()?),
            16 => ExprKind::Bound { op: self.compare()?, op_span: self.sp()?, value: self.bexpr()? },
            17 => ExprKind::In(self.bexpr()?),
            18 => ExprKind::Section(self.bexpr()?),
            19 => ExprKind::Subject,
            20 => ExprKind::Is { value: self.bexpr()?, pattern: Box::new(self.pattern()?) },
            21 => {
                let op = match self.n()? {
                    0 => BinOp::Add,
                    1 => BinOp::Sub,
                    2 => BinOp::Mul,
                    3 => BinOp::Div,
                    4 => BinOp::Rem,
                    5 => BinOp::Compare(self.compare()?),
                    6 => BinOp::And,
                    7 => BinOp::Or,
                    8 => BinOp::Both,
                    9 => BinOp::Either,
                    10 => BinOp::Otherwise,
                    _ => return None,
                };
                ExprKind::Binary { op, op_span: self.sp()?, left: self.bexpr()?, right: self.bexpr()? }
            }
            22 => {
                let k = self.n()?;
                let mut items = Vec::with_capacity(k);
                for _ in 0..k {
                    items.push(self.expr()?);
                }
                ExprKind::List { items, rest: self.oexpr()? }
            }
            23 => {
                let k = self.n()?;
                let mut parts = Vec::with_capacity(k);
                for _ in 0..k {
                    let spread = self.b()?;
                    let e = self.expr()?;
                    parts.push(if spread { Part::Spread(e) } else { Part::One(e) });
                }
                ExprKind::Concat { parts, walk: self.bexpr()? }
            }
            24 => ExprKind::Repeat { group: self.bexpr()?, count: self.bexpr()? },
            25 => {
                let k = self.n()?;
                let mut entries = Vec::with_capacity(k);
                for _ in 0..k {
                    entries.push(match self.n()? {
                        0 => Entry::statement(self.statement()?),
                        1 => Entry::Copy { from: self.expr()?, span: self.sp()? },
                        2 => Entry::Rule(std::rc::Rc::new(Rule {
                            key: self.pattern()?,
                            value: self.expr()?,
                            span: self.sp()?,
                            doc: self.os()?,
                            after_name: self.b()?,
                        })),
                        _ => return None,
                    });
                }
                ExprKind::Struct { entries }
            }
            26 => ExprKind::ListFor(self.for_()?),
            27 => ExprKind::StructFor(self.for_()?),
            28 => {
                let subject = self.bexpr()?;
                let k = self.n()?;
                let mut arms = Vec::with_capacity(k);
                for _ in 0..k {
                    arms.push(Arm { pattern: self.pattern()?, result: self.expr()?, span: self.sp()? });
                }
                ExprKind::Match { subject, arms }
            }
            _ => return None,
        };
        Some(Expr { kind, span: self.sp()? })
    }
}
