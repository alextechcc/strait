//! `f"…"`: a text with holes (section 2, OPEN_QUESTIONS 137). Pure notation, read here into
//! what it is short for: `f"{a} of {b:?}"` is the library's `Template` given its parts,
//! `Template: { template: "{} of {:?}", values: [a, b] }`, a `Str`: the text its parts write
//! (the book, "Texts with holes").
//!
//! A hole is `{expr}` or `{expr:spec}`, the spec Rust's (`crate::fmtspec`); a width or
//! precision `name$` becomes a position `N$` of a value put after the holes' values in
//! `values`, as Rust's `format!` does with a named argument. The names in a hole are those of
//! the place the text is written: a `template`, `values` or `text` there is not the field of
//! the braces it is short for, nor is `self` theirs (a hole is no struct), so each such name is
//! written with one `^` more.

use super::{join, mk, Parser, R, RESERVED};
use crate::book::ast::*;
use crate::fmtspec::{self, Count};
use proc_macro2::{Group, Literal, Span, TokenStream, TokenTree};

/// Reads the text of `f"…"`; `prefix` is the span of the `f`.
pub(super) fn template(prefix: Span, lit: &Literal) -> R<Expr> {
    let whole = join(prefix, lit.span());
    let src = lit.to_string();
    let raw = &src[1..src.len() - 1];
    let chars = crate::unescape_chars(raw, lit.span())?;
    let at = Places::new(&src, lit);
    let which = "f\"…\"";

    struct Hole {
        expr: Expr,
        spec: fmtspec::Spec,
    }
    let mut pieces: Vec<Result<String, Hole>> = Vec::new();
    let mut lit_text = String::new();
    let mut names: Vec<(String, Span)> = Vec::new();
    let n = chars.len();
    let c = |k: usize| chars.get(k).map(|x| x.0);
    let mut i = 0;
    while i < n {
        let ch = chars[i].0;
        if (ch == '{' || ch == '}') && c(i + 1) == Some(ch) {
            lit_text.push(ch);
            lit_text.push(ch);
            i += 2;
            continue;
        }
        if ch == '}' {
            return super::err(
                at.span(&chars, i, i + 1),
                format!("a `}}` in {which} that closes no hole: write `}}}}` for the brace"),
            );
        }
        if ch != '{' {
            lit_text.push(ch);
            i += 1;
            continue;
        }
        // the hole: up to the `}` that closes it, a `:` outside brackets and texts before the spec
        let mut j = i + 1;
        let mut depth = 0usize;
        let mut in_text = false;
        let mut colon = None;
        while j < n {
            let x = chars[j].0;
            if in_text {
                if x == '\\' {
                    j += 1;
                } else if x == '"' {
                    in_text = false;
                }
            } else {
                match x {
                    '"' => in_text = true,
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' => depth = depth.saturating_sub(1),
                    '}' if depth == 0 => break,
                    '}' => depth -= 1,
                    ':' if depth == 0 => {
                        colon = Some(j);
                        break;
                    }
                    _ => {}
                }
            }
            j += 1;
        }
        let end = match colon {
            Some(k) => (k + 1..n).find(|k| chars[*k].0 == '}'),
            None if j < n => Some(j),
            None => None,
        };
        let Some(end) = end else {
            return super::err(
                at.span(&chars, i, n),
                format!("a hole of {which} is not closed: end it with `}}`, or write `{{{{` for a brace"),
            );
        };
        let expr_end = colon.unwrap_or(end);
        let hole_span = at.span(&chars, i, end + 1);
        let code: String = chars[i + 1..expr_end].iter().map(|x| x.0).collect();
        if code.trim().is_empty() {
            return super::err(
                hole_span,
                format!(
                    "an empty hole: in {which} a hole holds the value it writes, as `{{name}}`"
                ),
            );
        }
        if code.trim().bytes().all(|b| b.is_ascii_digit()) {
            return super::err(
                hole_span,
                format!(
                    "`{{{}}}` is a position of `values`; in {which} a hole holds the value itself: write it, as `{{name}}`",
                    code.trim()
                ),
            );
        }
        let close = at.span(&chars, expr_end, expr_end + 1);
        let expr = at.expr(&chars, i + 1, expr_end, hole_span, close)?;
        let spec_text: String = match colon {
            Some(k) => chars[k + 1..end].iter().map(|x| x.0).collect(),
            None => String::new(),
        };
        let spec_span = match colon {
            Some(k) => at.span(&chars, k + 1, end),
            None => hole_span,
        };
        let mut spec = fmtspec::parse_spec(&spec_text)
            .map_err(|m| crate::Error::new("E-SYNTAX", spec_span, m))?;
        for count in [&mut spec.width, &mut spec.precision].into_iter().flatten() {
            match count {
                Count::Lit(_) => {}
                Count::Name(name) => {
                    if RESERVED.contains(&name.as_str()) || name == "_" {
                        return super::err(
                            spec_span,
                            format!("`{name}` is a word of the language and cannot be a width"),
                        );
                    }
                    if !names.iter().any(|(x, _)| x == name) {
                        names.push((name.clone(), spec_span));
                    }
                }
                Count::Index(k) => {
                    return super::err(
                        spec_span,
                        format!("in {which} a width or precision is a value's name, as `w$`, not a position of `values` (`{k}$`)"),
                    )
                }
                Count::Star => {
                    return super::err(
                        spec_span,
                        format!("in {which} a precision is a value's name, as `.p$`, not `.*`"),
                    )
                }
            }
        }
        if !lit_text.is_empty() {
            pieces.push(Ok(std::mem::take(&mut lit_text)));
        }
        pieces.push(Err(Hole { expr, spec }));
        i = end + 1;
    }
    if !lit_text.is_empty() {
        pieces.push(Ok(lit_text));
    }

    // the format text and the values: the holes' values, then the named widths
    let holes = pieces.iter().filter(|p| p.is_err()).count();
    let mut text = String::new();
    let mut with = Vec::new();
    for p in pieces {
        match p {
            Ok(t) => text.push_str(&t),
            Err(Hole { expr, mut spec }) => {
                for count in [&mut spec.width, &mut spec.precision].into_iter().flatten() {
                    if let Count::Name(name) = count {
                        let k = names.iter().position(|(x, _)| x == name).unwrap();
                        *count = Count::Index(holes + k);
                    }
                }
                text.push('{');
                if !spec.is_plain() {
                    text.push(':');
                    text.push_str(&spec.to_string());
                }
                text.push('}');
                with.push(expr);
            }
        }
    }
    for (name, span) in names {
        with.push(mk(ExprKind::Name(Name { name: crate::book::Sym::from(name), span }), span));
    }
    let mut bound = Vec::new();
    for e in &mut with {
        outward(e, &mut bound);
    }

    let field = |name: &str, right: Expr| {
        Entry::statement(Statement {
            left: Left::Pattern(Pattern {
                kind: PatternKind::Name(Name {
                    name: name.into(),
                    span: whole,
                }),
                span: whole,
            }),
            right,
            span: whole,
            doc: None,
        })
    };
    let fields = mk(
        ExprKind::Struct {
            entries: vec![
                field("template", mk(ExprKind::Text(text), whole)),
                field(
                    "values",
                    mk(
                        ExprKind::List {
                            items: with,
                            rest: None,
                        },
                        whole,
                    ),
                ),
            ],
        },
        whole,
    );
    Ok(mk(
        ExprKind::Binary {
            op: BinOp::Both,
            op_span: whole,
            left: Box::new(mk(
                ExprKind::Name(Name {
                    name: "Template".into(),
                    span: whole,
                }),
                whole,
            )),
            right: Box::new(fields),
        },
        whole,
    ))
}

/// Where each character of a text literal was written, so that the code of a hole is read
/// with the lines and columns it has in the source.
struct Places<'a> {
    lit: &'a Literal,
    /// For each character of the literal (its quotes included): its line and column, and the
    /// byte it starts at in the literal.
    pos: Vec<(usize, usize, usize)>,
    /// Whether the places are known (not inside `graph!`, where Rust does not give them).
    known: bool,
}

impl<'a> Places<'a> {
    fn new(src: &str, lit: &'a Literal) -> Self {
        let start = lit.span().start();
        let (mut line, mut col) = (start.line, start.column);
        let mut pos = Vec::new();
        for (b, ch) in src.char_indices() {
            pos.push((line, col, b));
            if ch == '\n' {
                line += 1;
                col = 0;
            } else {
                col += 1;
            }
        }
        pos.push((line, col, src.len()));
        Places {
            lit,
            pos,
            known: start.line > 0,
        }
    }

    /// The span of the unescaped characters `a..b` (positions in `chars`).
    fn span(&self, chars: &[(char, usize)], a: usize, b: usize) -> Span {
        let raw = |k: usize| chars.get(k).map(|x| x.1 + 1).unwrap_or(self.pos.len() - 2);
        let (from, to) = (raw(a), raw(b.max(a + 1) - 1) + 1);
        let bytes = self.pos[from].2..self.pos[to.min(self.pos.len() - 1)].2;
        self.lit.subspan(bytes).unwrap_or(self.lit.span())
    }

    /// The code of a hole, characters `a..b`, read as an expression.
    fn expr(
        &self,
        chars: &[(char, usize)],
        a: usize,
        b: usize,
        hole: Span,
        close: Span,
    ) -> R<Expr> {
        let mut code = String::new();
        let (mut line, mut col) = (1usize, 0usize);
        // inside a text in the code nothing is put between characters: its escapes are
        // shorter than they were written, and the columns after it catch up
        let (mut in_text, mut escaped) = (false, false);
        for &(ch, r) in &chars[a..b] {
            if self.known && !in_text {
                let (tl, tc, _) = self.pos[r + 1];
                if tl > line {
                    while line < tl {
                        code.push('\n');
                        line += 1;
                    }
                    col = 0;
                }
                if tl == line && tc > col {
                    code.extend(std::iter::repeat_n(' ', tc - col));
                    col = tc;
                }
            }
            code.push(ch);
            if in_text {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_text = false;
                }
            } else if ch == '"' {
                in_text = true;
            }
            if ch == '\n' {
                line += 1;
                col = 0;
            } else {
                col += 1;
            }
        }
        let ts: TokenStream = crate::tokens(&code).map_err(|e: proc_macro2::LexError| {
            crate::Error::new(
                "E-SYNTAX",
                hole,
                format!("the code of this hole cannot be read as tokens: {e}"),
            )
        })?;
        // inside `graph!` the tokens read from a text are not at their place in the source:
        // they all take the hole's span
        let first = chars[a..b].iter().find(|x| !x.0.is_whitespace());
        let placed = self.known
            && match (ts.clone().into_iter().next(), first) {
                (Some(t), Some(&(_, r))) => {
                    let s = t.span().start();
                    (s.line, s.column) == (self.pos[r + 1].0, self.pos[r + 1].1)
                }
                _ => false,
            };
        let ts = if placed { ts } else { respan(ts, hole) };
        let mut p = Parser::new(ts, close);
        let e = p.expr()?;
        p.done("in the hole: a hole holds one value, and its spec comes after a `:`")?;
        Ok(e)
    }
}

/// The tokens, all given one span (inside `graph!`, where the places of a hole's code are
/// not known).
fn respan(ts: TokenStream, span: Span) -> TokenStream {
    ts.into_iter()
        .map(|t| match t {
            TokenTree::Group(g) => {
                let mut n = Group::new(g.delimiter(), respan(g.stream(), span));
                n.set_span(span);
                TokenTree::Group(n)
            }
            mut t => {
                t.set_span(span);
                t
            }
        })
        .collect()
}

// ---- the names `template`, `values` and `text` in a hole ----

/// Writes each `template`, `values` and `text` in `e` that would find the field of the braces a hole is
/// in with one `^` more, so that it finds what it finds where the text is written. `bound`
/// holds the names made by the scopes inside the hole around `e`.
fn outward(e: &mut Expr, bound: &mut Vec<Vec<String>>) {
    use ExprKind as K;
    match &mut e.kind {
        K::Name(n) if is_field(&n.name) => {
            if !bound.iter().any(|s| s.iter().any(|x| *x == n.name)) {
                let name = n.clone();
                e.kind = K::Outer { name, up: 1 };
            }
        }
        K::Outer { name, up } if is_field(&name.name) => {
            let k = bound.iter().filter(|s| s.iter().any(|x| *x == name.name)).count() as u32;
            if *up >= k {
                *up += 1;
            }
        }
        K::Name(_)
        | K::Outer { .. }
        | K::Number(_)
        | K::Text(_)
        | K::Regex(_)
        | K::Bool(_)
        | K::Any
        | K::Never
        | K::Id { .. }
        | K::Subject
        | K::FieldName(_) => {}
        K::Section(x) => outward(x, bound),
        K::Field { base, .. } => outward(base, bound),
        K::Index { base, index } => {
            outward(base, bound);
            outward(index, bound);
        }
        K::Slice { base, from, to } => {
            outward(base, bound);
            for x in [from, to].into_iter().flatten() {
                outward(x, bound);
            }
        }
        K::Range { from, to } => {
            outward(from, bound);
            if let Some(t) = to {
                outward(t, bound);
            }
        }
        K::Neg(x) | K::Not(x) | K::In(x) => outward(x, bound),
        K::Bound { value, .. } => outward(value, bound),
        K::Is { value, pattern } => {
            outward(value, bound);
            outward_pattern(pattern, bound);
        }
        K::Binary { left, right, .. } => {
            outward(left, bound);
            outward(right, bound);
        }
        K::List { items, rest } => {
            for x in items {
                outward(x, bound);
            }
            if let Some(r) = rest {
                outward(r, bound);
            }
        }
        K::Concat { parts, walk } => {
            for x in parts {
                outward(x.inner_mut(), bound);
            }
            outward(walk, bound);
        }
        K::Repeat { group, count } => {
            outward(group, bound);
            outward(count, bound);
        }
        K::Struct { entries } => {
            let mut names: Vec<String> = entries
                .iter()
                .flat_map(|en| match en {
                    Entry::Statement(st) => match &st.left {
                        Left::Pattern(p) => p.names().into_iter().map(|n| n.name.to_string()).collect(),
                        _ => Vec::new(),
                    },
                    _ => Vec::new(),
                })
                .collect();
            // (braces have what every struct has, but a member written after `..` there,
            // which keeps its outer meaning in them)
            for k in crate::book::operators::EVERY_STRUCT {
                let copied = entries.iter().any(|en| matches!(en, Entry::Copy { from, .. } if matches!(&from.kind, K::Name(n) if n.name == *k)));
                if !copied {
                    names.push(k.to_string());
                }
            }
            bound.push(names);
            for en in entries {
                match en {
                    Entry::Statement(s) => outward_statement(std::rc::Rc::make_mut(s), bound),
                    Entry::Copy { from, .. } => outward(from, bound),
                    Entry::Rule(r) => {
                        let r = std::rc::Rc::make_mut(r);
                        bound.push(r.key.names().into_iter().map(|n| n.name.to_string()).collect());
                        outward_pattern(&mut r.key, bound);
                        outward(&mut r.value, bound);
                        bound.pop();
                    }
                }
            }
            bound.pop();
        }
        K::ListFor(f) | K::StructFor(f) => {
            let names = f
                .clauses
                .iter()
                .flat_map(|c| c.pattern.names().into_iter().map(|n| n.name.to_string()))
                .collect();
            bound.push(names);
            outward(&mut f.body, bound);
            for Clause { pattern, list, .. } in &mut f.clauses {
                outward_pattern(pattern, bound);
                outward(list, bound);
            }
            bound.pop();
        }
        K::Match { subject, arms } => {
            outward(subject, bound);
            for a in arms {
                bound.push(
                    a.pattern
                        .names()
                        .into_iter()
                        .map(|n| n.name.to_string())
                        .collect(),
                );
                outward_pattern(&mut a.pattern, bound);
                outward(&mut a.result, bound);
                bound.pop();
            }
        }
    }
}

/// A name a hole writes outward: a field of the braces a text is short for, or a member every
/// struct has, which those braces have too (`self`: a hole is no struct).
fn is_field(name: &str) -> bool {
    name == "template" || name == "values" || name == "text" || crate::book::operators::EVERY_STRUCT.contains(&name)
}

fn outward_statement(s: &mut Statement, bound: &mut Vec<Vec<String>>) {
    match &mut s.left {
        Left::Pattern(p) => outward_pattern(p, bound),
        Left::Condition(c) => outward(c, bound),
    }
    outward(&mut s.right, bound);
}

fn outward_pattern(p: &mut Pattern, bound: &mut Vec<Vec<String>>) {
    match &mut p.kind {
        PatternKind::Name(_) | PatternKind::Any => {}
        PatternKind::Within { pattern, set } => {
            outward_pattern(pattern, bound);
            outward(set, bound);
        }
        PatternKind::List { items, rest } => {
            for x in items {
                outward_pattern(x, bound);
            }
            if let Some(r) = rest {
                outward_pattern(r, bound);
            }
        }
        PatternKind::Struct { fields } => {
            for f in fields {
                outward_pattern(&mut f.pattern, bound);
            }
        }
        PatternKind::Seq { parts } => {
            for x in parts {
                outward_pattern(x.inner_mut(), bound);
            }
        }
        PatternKind::Test(e) => outward(e, bound),
    }
}
