//! The parser of the book's notation. Input is Rust tokens, so comments are already gone and
//! brackets, braces and parentheses arrive as groups. Doc comments are not gone: Rust's
//! tokenizer turns `/// text` into `#[doc = " text"]` and `//! text` into `#![doc = " text"]`.
//! They are taken out of the tokens before anything is read (`Parser::new`), so they stand
//! nowhere in the grammar and change no meaning (section 2, "Doc comments"); the `///` lines
//! just before a statement or a field are kept on it, and every `//!` line on the file.
//!
//! Ranks, loosest first (section 2, with the places the book leaves open filled in as noted):
//!
//! | rank | written | groups |
//! | --- | --- | --- |
//! | `\|` | `a \| b` | from the left |
//! | `:` | `a: b` | from the left |
//! | `or` | `a or b` | from the left |
//! | `and` | `a and b` | from the left |
//! | `not` | `not a` | prefix |
//! | comparisons | `a < b`, and the prefixes `> 0`, `in xs` | from the left |
//! | ranges | `a..b`, `a..=b` (short for `a..b + 1`), `a..` | not repeated |
//! | `+ -` | `a + b` | from the left |
//! | `* / %` | `a * b` | from the left |
//! | minus | `-a` | prefix |
//! | `.` and `[ ]` | `a.b`, `xs[i]` | from the left |

use super::ast::*;
use crate::Error;
use proc_macro2::{Delimiter, Spacing, Span, TokenStream, TokenTree};

mod holes;

type R<T> = Result<T, Error>;

fn err<T>(span: Span, msg: impl Into<String>) -> R<T> {
    Err(Error::new("E-SYNTAX", span, msg.into()))
}

/// The words that belong to the language and cannot be names (section 2).
pub const RESERVED: &[&str] = &[
    "match", "for", "in", "is", "and", "or", "not", "export", "include", "extern", "id", "as",
    "fn", "any", "never", "if", "then", "else", "where", "impl", "static",
];

/// What to write in place of a reserved word that the language keeps but gives no meaning
/// to: the habit it usually comes from, and the book's way of saying the same thing.
fn reserved_hint(word: &str) -> Option<&'static str> {
    Some(match word {
        "if" | "then" | "else" => {
            "There is no `if`: choose with a `match`, as in `match n > 0 { true => a, false => b }` (section 5)"
        }
        "fn" => {
            "There is no `fn`: write a struct whose field is computed from the others, `double: { n: Int, value: n * 2 }`, and give its fields with `:`: `(double: { n: 4 }).value` (section 3)"
        }
        "where" => "A condition is one more statement in the braces: `{ lo: Int, hi: Int, lo <= hi: true }` (section 3)",
        "any" => "Anything is written `_`",
        _ => return None,
    })
}

/// What a text that cannot be read as tokens most likely got wrong: a bracket that is never
/// closed or closes another kind, or a text in single quotes. The tokenizer says only that
/// it failed, so the text is read once more for the usual causes. `None` when none is found.
pub fn lex_hint(src: &str) -> Option<(usize, usize, String)> {
    let mut open: Vec<(char, usize, usize)> = Vec::new();
    let (mut line, mut col) = (1usize, 0usize);
    let cs: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        let here = (line, col);
        match c {
            '\n' => {
                line += 1;
                col = 0;
                i += 1;
                continue;
            }
            '/' if cs.get(i + 1) == Some(&'/') => {
                while i < cs.len() && cs[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            '"' => {
                // a text: to its closing quote, over escapes and lines
                i += 1;
                col += 1;
                let mut closed = false;
                while i < cs.len() {
                    match cs[i] {
                        '\\' => {
                            let next = cs.get(i + 1).copied();
                            if !matches!(next, Some('n' | 'r' | 't' | '\\' | '0' | '\'' | '"' | 'x' | 'u' | '\n' | '{' | '}') | None) {
                                let e = next.unwrap_or(' ');
                                return Some((line, col, format!("`\\{e}` is no escape: the escapes in a text are `\\n`, `\\t`, `\\r`, `\\\\`, `\\\"`, `\\0`, `\\x41` and `\\u{{…}}`")));
                            }
                            i += 1;
                            col += 1;
                        }
                        '"' => {
                            closed = true;
                            break;
                        }
                        '\n' => {
                            line += 1;
                            col = 0;
                            i += 1;
                            continue;
                        }
                        _ => {}
                    }
                    i += 1;
                    col += 1;
                }
                if !closed {
                    return Some((here.0, here.1, "this text is never closed: a text ends with `\"`".into()));
                }
            }
            '\'' => {
                // Rust reads 'a' as one character and 'name as a lifetime; anything longer
                // between single quotes is a text written the way another language writes it
                let close = cs[i + 1..].iter().take_while(|c| **c != '\n').position(|c| *c == '\'');
                if let Some(n) = close {
                    if n != 1 {
                        return Some((here.0, here.1, "a text is written in double quotes: \"…\"".into()));
                    }
                }
            }
            '(' | '[' | '{' => open.push((c, here.0, here.1)),
            ')' | ']' | '}' => {
                let want = match c {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                match open.pop() {
                    Some((o, ..)) if o == want => {}
                    Some((o, l, _)) => {
                        return Some((here.0, here.1, format!("this `{c}` closes the `{o}` opened on line {l}, which is another kind of bracket")));
                    }
                    None => return Some((here.0, here.1, format!("this `{c}` closes nothing: no bracket is open here"))),
                }
            }
            _ => {}
        }
        i += 1;
        col += 1;
    }
    open.pop().map(|(o, l, c)| (l, c, format!("this `{o}` is never closed")))
}

/// The error for a text the tokenizer refuses: the likely cause when one is found.
fn lex_error(src: &str, e: proc_macro2::LexError) -> Error {
    match lex_hint(src) {
        // the place is said in the message only when the error's own place is elsewhere
        Some((line, column, why)) => {
            let at = e.span().start();
            let place = if (at.line, at.column) == (line, column) {
                String::new()
            } else {
                format!(" (line {line}, column {})", column + 1)
            };
            Error::new("E-SYNTAX", e.span(), format!("the text cannot be read{place}: {why}"))
        }
        None => Error::new(
            "E-SYNTAX",
            e.span(),
            format!("the text cannot be read as tokens: {e}"),
        ),
    }
}

/// A parser's error with what to write instead moved to its help: the parser says both in
/// one text, as "expected …, found …: what to write" or "what is wrong. What to write".
fn with_hint_as_help(mut e: Error) -> Error {
    if e.help.is_some() {
        return e;
    }
    // the places outside backticks where `pat` starts
    let outside = |text: &str, pat: &str| -> Option<usize> {
        let mut quoted = false;
        for (i, c) in text.char_indices() {
            if c == '`' {
                quoted = !quoted;
            } else if !quoted && text[i..].starts_with(pat) {
                return Some(i);
            }
        }
        None
    };
    let m = e.message.clone();
    let cut = match m.find(", found ") {
        // after what was found: the found thing is quoted or a few words
        Some(f) => outside(&m[f..], ": ").map(|i| (f + i, 2)),
        None => outside(&m, ". ").map(|i| (i, 2)),
    };
    if let Some((at, skip)) = cut {
        let (head, rest) = (m[..at].to_string(), m[at + skip..].to_string());
        if !rest.is_empty() && !head.is_empty() {
            let mut c = rest.chars();
            let help: String = match c.next() {
                Some(f) => f.to_lowercase().chain(c).collect(),
                None => String::new(),
            };
            e.message = head;
            e.help = Some(help);
        }
    }
    e
}

/// Parses a whole program: its items, in source order.
pub fn parse_program(ts: TokenStream) -> R<Program> {
    parse_items(ts).map_err(with_hint_as_help)
}

fn parse_items(ts: TokenStream) -> R<Program> {
    let mut p = Parser::top(ts);
    let mut items = Vec::new();
    while !p.at_end() {
        let doc = p.doc_here();
        let mut item = p.item()?;
        match &mut item {
            Item::Statement(s) => s.doc = doc,
            _ => {}
        }
        items.push(item);
        items.append(&mut p.pending);
    }
    let lines = p.file_docs.borrow();
    let doc = (!lines.is_empty()).then(|| lines.join("\n"));
    Ok(Program { items, doc, silences: Vec::new(), parts: Vec::new() })
}

/// Parses a program from its text. `//` comments are dropped by the Rust tokenizer, except
/// that `// silence: W-…` at the end of a line is kept, as `Program::silences`.
pub fn parse_program_str(src: &str) -> R<Program> {
    let ts: TokenStream = crate::tokens(src).map_err(|e| lex_error(src, e))?;
    let silences = super::silence::silences(src, &ts);
    let mut p = parse_program(ts)?;
    p.silences = silences;
    Ok(p)
}

/// Parses one expression (handy for tests and tools).
pub fn parse_expr_str(src: &str) -> R<Expr> {
    let ts: TokenStream = crate::tokens(src).map_err(|e| lex_error(src, e))?;
    let mut p = Parser::top(ts);
    let e = p.expr().map_err(with_hint_as_help)?;
    p.done("after the expression").map_err(with_hint_as_help)?;
    Ok(e)
}

fn join(a: Span, b: Span) -> Span {
    a.join(b).unwrap_or(a)
}

fn mk(kind: ExprKind, span: Span) -> Expr {
    Expr { kind, span }
}

struct Parser {
    toks: Vec<TokenTree>,
    pos: usize,
    /// The `///` lines written just before the token at each position (doc comments are
    /// not tokens of the grammar).
    docs: std::collections::HashMap<usize, Vec<String>>,
    /// The `//!` lines of the whole text, wherever they are written: they document the
    /// file.
    file_docs: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    /// Where the tokens end: the closing delimiter of the group, or the last token of the
    /// text.
    end: Span,
    /// While reading the value a `match` looks at: a `{` there opens the arms.
    no_brace: bool,
    /// Items read with the one just read (`export App: …;` is a statement and an export).
    pending: Vec<Item>,
    /// Inside a statement: the name of the outermost one, by which an `id` written in it is
    /// shown (`None` when its left is not one name).
    shown: Option<Option<String>>,
    /// Inside a field of the outermost statement: that field's name (`rows` of `Todos: {
    /// rows: … }`), by which an `id[k]` written in it is shown.
    top_field: Option<String>,
    /// How many statements the cursor is inside.
    depth: u32,
}

impl Parser {
    fn new(ts: TokenStream, end: Span) -> Self {
        let mut p = Parser {
            toks: Vec::new(),
            pos: 0,
            docs: Default::default(),
            file_docs: Default::default(),
            end,
            no_brace: false,
            pending: Vec::new(),
            shown: None,
            top_field: None,
            depth: 0,
        };
        p.take_tokens(ts);
        p
    }
    /// Keeps the tokens of the grammar; each doc comment (`#[doc = "…"]` or `#![doc = "…"]`
    /// as Rust's tokenizer writes `///` and `//!`) is noted instead, the `///` lines with the
    /// token that follows them. Lines with nothing after them in their group are dropped.
    fn take_tokens(&mut self, ts: TokenStream) {
        let all: Vec<TokenTree> = ts.into_iter().collect();
        let mut pending: Vec<String> = Vec::new();
        let mut i = 0;
        while i < all.len() {
            let hash = matches!(&all[i], TokenTree::Punct(p) if p.as_char() == '#');
            if hash {
                let inner = matches!(all.get(i + 1), Some(TokenTree::Punct(p)) if p.as_char() == '!');
                let at = if inner { i + 2 } else { i + 1 };
                if let Some(text) = all.get(at).and_then(doc_text) {
                    if inner {
                        self.file_docs.borrow_mut().push(text);
                    } else {
                        pending.push(text);
                    }
                    i = at + 1;
                    continue;
                }
            }
            if !pending.is_empty() {
                self.docs.insert(self.toks.len(), std::mem::take(&mut pending));
            }
            self.toks.push(all[i].clone());
            i += 1;
        }
    }
    /// The parser of a whole text: the end is at its last token.
    fn top(ts: TokenStream) -> Self {
        let mut p = Parser::new(ts, Span::call_site());
        if let Some(t) = p.toks.last() {
            p.end = t.span();
        }
        p
    }
    fn sub(&self, ts: TokenStream, end: Span) -> Self {
        let mut p = Parser {
            toks: Vec::new(),
            pos: 0,
            docs: Default::default(),
            file_docs: self.file_docs.clone(),
            end,
            no_brace: false,
            pending: Vec::new(),
            shown: self.shown.clone(),
            top_field: self.top_field.clone(),
            depth: self.depth,
        };
        p.take_tokens(ts);
        p
    }
    /// The `///` lines written just before the token at the cursor, as one Markdown text.
    fn doc_here(&self) -> Option<String> {
        self.docs.get(&self.pos).map(|lines| lines.join("\n"))
    }

    // ---- tokens ----

    fn at_end(&self) -> bool {
        self.pos >= self.toks.len()
    }
    fn span(&self) -> Span {
        self.toks
            .get(self.pos)
            .map(|t| t.span())
            .unwrap_or(self.end)
    }
    fn tok(&self, i: usize) -> Option<&TokenTree> {
        self.toks.get(self.pos + i)
    }
    fn punct_at(&self, i: usize, c: char) -> bool {
        matches!(self.tok(i), Some(TokenTree::Punct(p)) if p.as_char() == c)
    }
    fn joint_at(&self, i: usize) -> bool {
        matches!(self.tok(i), Some(TokenTree::Punct(p)) if p.spacing() == Spacing::Joint)
    }
    /// Two punctuation characters written together, like `==` or `..`.
    fn op2(&self, a: char, b: char) -> bool {
        self.punct_at(0, a) && self.joint_at(0) && self.punct_at(1, b)
    }
    /// One punctuation character that is not the start of one of the listed pairs.
    fn op1(&self, a: char, not_before: &[char]) -> bool {
        self.punct_at(0, a)
            && !(self.joint_at(0) && not_before.iter().any(|b| self.punct_at(1, *b)))
    }
    fn eat_op1(&mut self, a: char, not_before: &[char]) -> bool {
        if self.op1(a, not_before) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn eat_op2(&mut self, a: char, b: char) -> bool {
        if self.op2(a, b) {
            self.pos += 2;
            true
        } else {
            false
        }
    }
    fn word(&self) -> Option<String> {
        match self.tok(0) {
            Some(TokenTree::Ident(i)) => Some(i.to_string()),
            _ => None,
        }
    }
    fn is_word(&self, w: &str) -> bool {
        self.word().as_deref() == Some(w)
    }
    fn eat_word(&mut self, w: &str) -> bool {
        if self.is_word(w) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn group(&self, d: Delimiter) -> bool {
        matches!(self.tok(0), Some(TokenTree::Group(g)) if g.delimiter() == d)
    }
    /// Takes the group at the cursor: its tokens, its whole span, its closing span.
    fn take_group(&mut self) -> (TokenStream, Span, Span) {
        match self.toks[self.pos].clone() {
            TokenTree::Group(g) => {
                self.pos += 1;
                (g.stream(), g.span(), g.span_close())
            }
            _ => unreachable!("take_group without a group"),
        }
    }
    fn eat_comma(&mut self) -> bool {
        self.eat_op1(',', &[])
    }
    /// A single `:` (not `::`).
    fn colon(&self) -> bool {
        self.op1(':', &[':'])
    }
    fn arrow(&self) -> bool {
        self.op2('-', '>')
    }
    fn done(&self, what: &str) -> R<()> {
        if self.at_end() {
            Ok(())
        } else {
            let instead = self.habit();
            err(
                self.span(),
                format!("unexpected `{}` {what}{instead}", self.toks[self.pos]),
            )
        }
    }
    /// What to say after "found …" when the token found is a habit from another language.
    fn habit(&self) -> &'static str {
        match self.tok(0) {
            Some(TokenTree::Punct(p)) if p.as_char() == '?' => {
                ": there is no `c ? a : b`; choose with `match c { true => a, false => b }` (section 5)"
            }
            Some(TokenTree::Punct(p)) if p.as_char() == '=' && !self.op2('=', '=') && !self.op2('=', '>') => {
                ": a statement is `name: set;`, and says what the name is (section 2)"
            }
            Some(TokenTree::Punct(p)) if p.as_char() == '^' => {
                ": `^name` is the name the nearest one hides (section 3); there is no power operator, write `x * x`"
            }
            _ => "",
        }
    }
    fn describe(&self) -> String {
        match self.tok(0) {
            None => "the end".into(),
            Some(TokenTree::Group(g)) => match g.delimiter() {
                Delimiter::Brace => "`{`".into(),
                Delimiter::Bracket => "`[`".into(),
                Delimiter::Parenthesis => "`(`".into(),
                Delimiter::None => "a group".into(),
            },
            Some(t) => format!("`{t}`"),
        }
    }

    /// A name: an identifier that is not a word of the language.
    fn name(&mut self, what: &str) -> R<Name> {
        match self.tok(0) {
            Some(TokenTree::Ident(i)) => {
                let s = i.to_string();
                let span = i.span();
                if RESERVED.contains(&s.as_str()) || s == "_" || s == "true" || s == "false" {
                    let instead = match reserved_hint(&s) {
                        Some(h) => format!(". {h}"),
                        None => String::new(),
                    };
                    return err(
                        span,
                        format!("`{s}` is a word of the language and cannot be {what}{instead}"),
                    );
                }
                self.pos += 1;
                Ok(Name {
                    name: s.strip_prefix("r#").unwrap_or(&s).to_string(),
                    span,
                })
            }
            _ => err(
                self.span(),
                format!("expected {what}, found {}", self.describe()),
            ),
        }
    }

    // ---- items ----

    fn item(&mut self) -> R<Item> {
        let start = self.span();
        if self.eat_word("include") {
            // `include ["a.graph", "b.graph"]`: the files, read as one file
            if self.group(Delimiter::Bracket) {
                let (ts, gspan, _) = self.take_group();
                let mut files = Vec::new();
                let mut expect_name = true;
                for t in ts {
                    match (&t, expect_name) {
                        (TokenTree::Literal(l), true) => match text_literal(&l.to_string(), l.span())? {
                            Some(f) => {
                                files.push((f, l.span()));
                                expect_name = false;
                            }
                            None => return err(l.span(), "`include [ … ]` lists file names in double quotes"),
                        },
                        (TokenTree::Punct(p), false) if p.as_char() == ',' => expect_name = true,
                        _ => return err(t.span(), "`include [ … ]` lists file names in double quotes, parted by `,`"),
                    }
                }
                if files.is_empty() {
                    return err(gspan, "`include [ … ]` lists at least one file name");
                }
                let (file, file_span) = files.remove(0);
                let as_name = if self.eat_word("as") {
                    Some(self.name("the name after `as`")?)
                } else {
                    None
                };
                let span = join(start, self.end_item("`include`")?);
                return Ok(Item::Include(Include {
                    file,
                    file_span,
                    more: files,
                    as_name,
                    span,
                }));
            }
            let (file, file_span) = match self.tok(0) {
                Some(TokenTree::Literal(l)) => {
                    let s = l.to_string();
                    let span = l.span();
                    match text_literal(&s, span)? {
                        Some(t) => (t, span),
                        None => {
                            return err(
                                span,
                                "`include` is followed by a file name in double quotes",
                            )
                        }
                    }
                }
                _ => {
                    return err(
                        self.span(),
                        "`include` is followed by a file name in double quotes",
                    )
                }
            };
            self.pos += 1;
            let as_name = if self.eat_word("as") {
                Some(self.name("the name after `as`")?)
            } else {
                None
            };
            let span = join(start, self.end_item("`include`")?);
            return Ok(Item::Include(Include {
                file,
                file_span,
                more: Vec::new(),
                as_name,
                span,
            }));
        }
        if self.eat_word("export") {
            // `export App: { … };`: the statement, then `export App;` (the same as writing
            // the two)
            let at = self.pos;
            let name = self.name("the name after `export`")?;
            if self.colon() {
                self.pos = at;
                let s = self.statement()?;
                let end = self.end_item("the statement")?;
                self.pending.push(Item::Export(Export {
                    name,
                    path: None,
                    span: join(start, end),
                }));
                return Ok(Item::Statement(s));
            }
            let path = self.rust_path()?;
            let span = join(start, self.end_item("the `export`")?);
            return Ok(Item::Export(Export { name, path, span }));
        }
        if self.eat_word("extern") {
            let name = self.name("the name after `extern`")?;
            if self.colon() {
                self.pos += 1;
                if !self.eat_word("fn") {
                    return err(
                        self.span(),
                        "after `extern name:` comes the Rust signature, `fn (A, B) => C`",
                    );
                }
                if !self.group(Delimiter::Parenthesis) {
                    return err(
                        self.span(),
                        "after `fn` come the input sets in parentheses: `fn (A, B) => C`",
                    );
                }
                let (ts, _, close) = self.take_group();
                let mut sp = self.sub(ts, close);
                let mut inputs = Vec::new();
                while !sp.at_end() {
                    inputs.push(sp.expr()?);
                    if !sp.eat_comma() {
                        sp.done("in the inputs: separate them with `,`")?;
                    }
                }
                if !self.eat_op2('=', '>') {
                    return err(
                        self.span(),
                        "expected `=>` and the output set after the inputs",
                    );
                }
                let output = self.expr()?;
                let path = self.rust_path()?;
                let span = join(start, self.end_item("the `extern`")?);
                return Ok(Item::ExternRustFn(ExternRustFn {
                    name,
                    inputs,
                    output,
                    path,
                    span,
                }));
            }
            let path = self.rust_path()?;
            let span = join(start, self.end_item("the `extern`")?);
            return Ok(Item::ExternType(ExternType { name, path, span }));
        }
        let s = self.statement()?;
        self.end_item("the statement")?;
        Ok(Item::Statement(s))
    }

    /// The `;` that ends an item; gives its span.
    fn end_item(&mut self, what: &str) -> R<Span> {
        let span = self.span();
        if self.eat_op1(';', &[]) {
            Ok(span)
        } else {
            err(
                span,
                format!(
                    "expected `;` at the end of {what}, found {}{}",
                    self.describe(),
                    self.habit()
                ),
            )
        }
    }

    /// `= rust::path` up to the `;`, if there is one.
    fn rust_path(&mut self) -> R<Option<RustPath>> {
        if !self.op1('=', &['=', '>']) {
            return Ok(None);
        }
        self.pos += 1;
        let first = self.span();
        let mut toks = Vec::new();
        while !self.at_end() && !self.punct_at(0, ';') {
            toks.push(self.toks[self.pos].clone());
            self.pos += 1;
        }
        if toks.is_empty() {
            return err(first, "expected a Rust path after `=`");
        }
        let span = join(first, toks.last().unwrap().span());
        let tokens: TokenStream = toks.into_iter().collect();
        let text = tokens.to_string();
        Ok(Some(RustPath { tokens, text, span }))
    }

    // ---- statements ----

    fn statement(&mut self) -> R<Statement> {
        let first = self.head()?;
        self.statement_after(first)
    }

    /// The rest of a statement whose first expression has been read.
    fn statement_after(&mut self, first: Expr) -> R<Statement> {
        if self.colon() {
            self.pos += 1;
            // an `id` is shown by the name of the outermost statement it is written in, and
            // an `id[k]` by the field of it as well
            let outer = self.shown.is_none();
            if outer {
                self.shown = Some(match &first.kind {
                    ExprKind::Name(n) => Some(n.name.clone()),
                    _ => None,
                });
            }
            let field = self.top_field.clone();
            if self.depth == 1 {
                self.top_field = match &first.kind {
                    ExprKind::Name(n) => Some(n.name.clone()),
                    _ => None,
                };
            }
            self.depth += 1;
            let right = self.expr();
            self.depth -= 1;
            self.top_field = field;
            if outer {
                self.shown = None;
            }
            let right = right?;
            let span = join(first.span, right.span);
            return Ok(Statement {
                left: left_of(first),
                right,
                span,
                doc: None,
            });
        }
        if self.arrow() {
            // `value -> name` is gone: a statement is written name first
            let at = self.span();
            self.pos += 2;
            let target = self.expr()?;
            return Err(Error::new(
                "E-SYNTAX",
                join(at, target.span),
                "`->` is not part of the language: a statement is written name first, `name: value`",
            )
            .with_help(format!("write `{}: {}`", plain(&target), plain(&first))));
        }
        err(
            self.span(),
            format!(
                "expected `:` in the statement, found {}{}",
                self.describe(),
                self.habit()
            ),
        )
    }

    // ---- expressions, loosest first ----

    /// An expression: a chain `a: b: c`, which narrows `a` by `b` and then by `c`. `:` is
    /// the loosest operator, looser than `|`: `(Int: >= 0) | Str`.
    fn expr(&mut self) -> R<Expr> {
        let mut e = self.either()?;
        loop {
            let s = self.span();
            if !self.colon() {
                return Ok(e);
            }
            self.pos += 1;
            let r = self.either()?;
            e = Self::binary(BinOp::Both, s, e, r);
        }
    }

    /// The thing a statement, a field or a `for` narrows: what stands before its first `:`.
    fn head(&mut self) -> R<Expr> {
        self.either()
    }

    fn binary(op: BinOp, op_span: Span, left: Expr, right: Expr) -> Expr {
        let span = join(left.span, right.span);
        mk(
            ExprKind::Binary {
                op,
                op_span,
                left: Box::new(left),
                right: Box::new(right),
            },
            span,
        )
    }

    fn either(&mut self) -> R<Expr> {
        let mut e = self.both()?;
        loop {
            if self.op2('|', '|') {
                return err(self.span(), "`||` is not part of the language: `|` is what is in either, `or` combines Bools");
            }
            let s = self.span();
            if !self.eat_op1('|', &[]) {
                return Ok(e);
            }
            let r = self.both()?;
            e = Self::binary(BinOp::Either, s, e, r);
        }
    }

    /// The rank `&` had. `&` is gone (`:` is the one narrowing operator): it is refused with
    /// the `:` form as help.
    fn both(&mut self) -> R<Expr> {
        let e = self.otherwise()?;
        if self.op2('&', '&') {
            return err(self.span(), "`&&` is not part of the language: `:` narrows, `and` combines Bools");
        }
        let s = self.span();
        if !self.eat_op1('&', &[]) {
            return Ok(e);
        }
        let r = self.otherwise()?;
        Err(Error::new(
            "E-SYNTAX",
            s,
            "`&` is not part of the language: `:` narrows, `Room: { w: 3 }`",
        )
        .with_help(format!(
            "write `{}: {}` (in parentheses beside a `|`: `:` is looser than `|`)",
            plain(&e),
            plain(&r)
        )))
    }

    /// `a ?? b`: `a`, or `b` where `a` is `None` (OPEN_QUESTIONS 54). Looser than `or` and
    /// tighter than `|`: `x.n ?? 0 + 1` is `x.n ?? (0 + 1)`.
    fn otherwise(&mut self) -> R<Expr> {
        let mut e = self.or()?;
        loop {
            let s = self.span();
            if !self.eat_op2('?', '?') {
                return Ok(e);
            }
            let r = self.or()?;
            e = Self::binary(BinOp::Otherwise, s, e, r);
        }
    }

    fn or(&mut self) -> R<Expr> {
        let mut e = self.and()?;
        loop {
            let s = self.span();
            if !self.eat_word("or") {
                return Ok(e);
            }
            let r = self.and()?;
            e = Self::binary(BinOp::Or, s, e, r);
        }
    }

    fn and(&mut self) -> R<Expr> {
        let mut e = self.not()?;
        loop {
            let s = self.span();
            if !self.eat_word("and") {
                return Ok(e);
            }
            let r = self.not()?;
            e = Self::binary(BinOp::And, s, e, r);
        }
    }

    fn not(&mut self) -> R<Expr> {
        let s = self.span();
        if self.eat_word("not") {
            let e = self.not()?;
            let span = join(s, e.span);
            return Ok(mk(ExprKind::Not(Box::new(e)), span));
        }
        self.compare()
    }

    /// A comparison operator at the cursor, and how many tokens it takes.
    fn compare_op(&self) -> Option<(Compare, usize)> {
        if self.op2('=', '=') {
            Some((Compare::Eq, 2))
        } else if self.op2('!', '=') {
            Some((Compare::Ne, 2))
        } else if self.op2('<', '=') {
            Some((Compare::Le, 2))
        } else if self.op2('>', '=') {
            Some((Compare::Ge, 2))
        } else if self.op1('<', &['=', '<']) {
            Some((Compare::Lt, 1))
        } else if self.op1('>', &['=', '>']) {
            Some((Compare::Gt, 1))
        } else {
            None
        }
    }

    /// Whether the cursor is at a test with its subject left out (`% 2 == 0`,
    /// `.len <= 80`): an operator of arithmetic other than `-` (which is a minus sign), or a
    /// field read followed by more of the test. `.x` alone is a field name as a value.
    fn at_section(&self) -> bool {
        if self.op1('%', &['=']) || self.op1('*', &['=']) || self.op1('/', &['=']) {
            return true;
        }
        if self.op1('+', &['=']) {
            return true;
        }
        if self.punct_at(0, '.') && !self.op2('.', '.') {
            if !matches!(self.tok(1), Some(TokenTree::Ident(_))) {
                return false;
            }
            return match self.tok(2) {
                Some(TokenTree::Punct(p)) => {
                    matches!(p.as_char(), '.' | '=' | '!' | '<' | '>' | '+' | '-' | '*' | '/' | '%')
                }
                Some(TokenTree::Group(g)) => g.delimiter() == Delimiter::Bracket,
                Some(TokenTree::Ident(i)) => i.to_string() == "is",
                _ => false,
            };
        }
        false
    }

    /// The operands of a test with its subject left out, up to its comparison: the subject,
    /// then what is done to it (`% 2`, `.len`, `* 2 + 1`).
    fn section_operand(&mut self) -> R<Expr> {
        let s = self.span();
        let subject = mk(ExprKind::Subject, s);
        if self.punct_at(0, '.') {
            let e = self.postfix_after(subject)?;
            let e = self.mul_rest(e)?;
            return self.add_rest(e);
        }
        if self.op1('+', &['=']) {
            return self.add_rest(subject);
        }
        let e = self.mul_rest(subject)?;
        self.add_rest(e)
    }

    fn compare(&mut self) -> R<Expr> {
        let s = self.span();
        let section = self.at_section();
        let mut e = if section {
            self.section_operand()?
        } else if let Some((op, n)) = self.compare_op() {
            // `> 0`, `<= hi`, `== a`: a bound
            self.pos += n;
            let v = self.range()?;
            let span = join(s, v.span);
            mk(
                ExprKind::Bound {
                    op,
                    op_span: s,
                    value: Box::new(v),
                },
                span,
            )
        } else if self.eat_word("in") {
            let v = self.range()?;
            let span = join(s, v.span);
            mk(ExprKind::In(Box::new(v)), span)
        } else {
            self.range()?
        };
        loop {
            if let Some((op, n)) = self.compare_op() {
                let os = self.span();
                self.pos += n;
                let r = self.range()?;
                e = Self::binary(BinOp::Compare(op), os, e, r);
            } else if self.eat_word("is") {
                // `x is P`: any pattern, read at the rank of the comparisons
                let p = self.is_pattern()?;
                let span = join(e.span, p.span);
                e = mk(
                    ExprKind::Is {
                        value: Box::new(e),
                        pattern: Box::new(to_pattern(p)),
                    },
                    span,
                );
            } else {
                break;
            }
        }
        if section {
            if !matches!(
                e.kind,
                ExprKind::Binary {
                    op: BinOp::Compare(_),
                    ..
                } | ExprKind::Is { .. }
            ) {
                return err(
                    e.span,
                    "a test with its subject left out ends in a comparison: `% 2 == 0`, `.len <= 80`",
                );
            }
            let span = join(s, e.span);
            e = mk(ExprKind::Section(Box::new(e)), span);
        }
        Ok(e)
    }

    /// The pattern after `is`: a bound (`< 4`), `in xs`, or a value at the rank above the
    /// comparisons.
    fn is_pattern(&mut self) -> R<Expr> {
        let s = self.span();
        if let Some((op, n)) = self.compare_op() {
            self.pos += n;
            let v = self.range()?;
            let span = join(s, v.span);
            return Ok(mk(
                ExprKind::Bound {
                    op,
                    op_span: s,
                    value: Box::new(v),
                },
                span,
            ));
        }
        if self.eat_word("in") {
            let v = self.range()?;
            let span = join(s, v.span);
            return Ok(mk(ExprKind::In(Box::new(v)), span));
        }
        self.range()
    }

    fn range(&mut self) -> R<Expr> {
        let from = self.add()?;
        if !self.op2('.', '.') {
            return Ok(from);
        }
        // (both dots: a range with no end ends there)
        let dots = join(self.span(), self.toks[self.pos + 1].span());
        self.pos += 2;
        let to = if self.inclusive_mark() {
            Some(Box::new(self.inclusive_end()?))
        } else if self.starts_operand() {
            Some(Box::new(self.add()?))
        } else {
            None
        };
        if self.op2('.', '.') {
            return err(
                self.span(),
                "a range has one `..`; put parentheses around a range used inside another",
            );
        }
        let span = join(from.span, to.as_ref().map(|t| t.span).unwrap_or(dots));
        Ok(mk(
            ExprKind::Range {
                from: Box::new(from),
                to,
            },
            span,
        ))
    }

    /// The `=` of `a..=b`, at the cursor just after the `..` (and not the start of `==`).
    fn inclusive_mark(&self) -> bool {
        self.op1('=', &['=', '>'])
    }

    /// The end of `a..=b`, which is short for `a..b + 1` (section 4): the end written, and
    /// one more: `1..=10` is `1..10 + 1` (the parser works nothing out; book, "Literals").
    fn inclusive_end(&mut self) -> R<Expr> {
        let eq = self.span();
        self.pos += 1;
        if !self.starts_operand() {
            return err(
                eq,
                "`..=` needs an end: `a..=b` is the whole numbers from `a` up to and including `b`",
            );
        }
        let b = self.add()?;
        let one = mk(
            ExprKind::Number(NumberLit {
                text: "1".into(),
                suffix: None,
            }),
            eq,
        );
        Ok(Self::binary(BinOp::Add, eq, b, one))
    }

    /// Whether the cursor is at something that can begin an operand of `+`: used to tell
    /// `1..` (no end) from `1..n`.
    fn starts_operand(&self) -> bool {
        match self.tok(0) {
            None => false,
            Some(TokenTree::Literal(_)) => true,
            Some(TokenTree::Group(g)) => g.delimiter() != Delimiter::Brace || !self.no_brace,
            Some(TokenTree::Ident(i)) => {
                let s = i.to_string();
                !RESERVED.contains(&s.as_str()) || matches!(s.as_str(), "match" | "never" | "id")
            }
            Some(TokenTree::Punct(p)) => match p.as_char() {
                '-' => !self.arrow(),
                '.' => !self.op2('.', '.'),
                '^' => true,
                _ => false,
            },
        }
    }

    fn add(&mut self) -> R<Expr> {
        let e = self.mul()?;
        self.add_rest(e)
    }

    /// `+` and `-` after a first operand already read.
    fn add_rest(&mut self, mut e: Expr) -> R<Expr> {
        loop {
            let s = self.span();
            let op = if self.eat_op1('+', &['=']) {
                BinOp::Add
            } else if self.eat_op1('-', &['>', '=']) {
                BinOp::Sub
            } else {
                return Ok(e);
            };
            let r = self.mul()?;
            e = Self::binary(op, s, e, r);
        }
    }

    fn mul(&mut self) -> R<Expr> {
        let e = self.unary()?;
        self.mul_rest(e)
    }

    /// `*`, `/` and `%` after a first operand already read.
    fn mul_rest(&mut self, mut e: Expr) -> R<Expr> {
        loop {
            let s = self.span();
            let op = if self.eat_op1('*', &['=']) {
                BinOp::Mul
            } else if self.eat_op1('/', &['=']) {
                BinOp::Div
            } else if self.eat_op1('%', &['=']) {
                BinOp::Rem
            } else {
                return Ok(e);
            };
            let r = self.unary()?;
            e = Self::binary(op, s, e, r);
        }
    }

    fn unary(&mut self) -> R<Expr> {
        if !self.op1('-', &['>']) {
            return self.postfix();
        }
        let minus = self.span();
        // A minus sign written straight before a number is part of it (section 2).
        if let Some(TokenTree::Literal(l)) = self.tok(1) {
            if minus.end() == l.span().start() {
                let (s, ls) = (l.to_string(), l.span());
                if let Some(mut n) = number_literal(&s, ls)? {
                    self.pos += 2;
                    n.text.insert(0, '-');
                    let e = mk(ExprKind::Number(n), join(minus, ls));
                    return self.postfix_after(e);
                }
            }
        }
        self.pos += 1;
        let e = self.unary()?;
        let span = join(minus, e.span);
        Ok(mk(ExprKind::Neg(Box::new(e)), span))
    }

    fn postfix(&mut self) -> R<Expr> {
        let e = self.primary()?;
        self.postfix_after(e)
    }

    fn postfix_after(&mut self, mut e: Expr) -> R<Expr> {
        loop {
            if self.punct_at(0, '.') && !self.op2('.', '.') {
                self.pos += 1;
                let name = self.field_name()?;
                let span = join(e.span, name.span);
                e = mk(
                    ExprKind::Field {
                        base: Box::new(e),
                        name,
                    },
                    span,
                );
            } else if self.group(Delimiter::Bracket) {
                let (ts, gspan, close) = self.take_group();
                let span = join(e.span, gspan);
                e = self.index(e, ts, gspan, close, span)?;
            } else {
                return Ok(e);
            }
        }
    }

    /// The word after `.`: any identifier, words of the language included (`v.type`).
    fn field_name(&mut self) -> R<Name> {
        match self.tok(0) {
            Some(TokenTree::Ident(i)) => {
                let s = i.to_string();
                let span = i.span();
                self.pos += 1;
                Ok(Name {
                    name: s.strip_prefix("r#").unwrap_or(&s).to_string(),
                    span,
                })
            }
            Some(TokenTree::Literal(l))
                if l.to_string().starts_with(|c: char| c.is_ascii_digit()) =>
            {
                err(
                    l.span(),
                    "a position of a list is read with brackets, as `xs[1]`, not with `.`",
                )
            }
            _ => err(
                self.span(),
                format!("expected a field name after `.`, found {}", self.describe()),
            ),
        }
    }

    fn index(
        &mut self,
        base: Expr,
        ts: TokenStream,
        gspan: Span,
        close: Span,
        span: Span,
    ) -> R<Expr> {
        let mut sp = self.sub(ts, close);
        if sp.at_end() {
            return err(gspan, "expected a position between the brackets");
        }
        if sp.eat_op2('.', '.') {
            // `xs[..3]`
            if sp.at_end() {
                return err(gspan, "`xs[..]` is the whole list: write `xs`");
            }
            let to = if sp.inclusive_mark() {
                sp.inclusive_end()?
            } else {
                sp.add()?
            };
            sp.done("in the brackets")?;
            return Ok(mk(
                ExprKind::Slice {
                    base: Box::new(base),
                    from: None,
                    to: Some(Box::new(to)),
                },
                span,
            ));
        }
        let i = sp.expr()?;
        sp.done("in the brackets")?;
        Ok(match i.kind {
            ExprKind::Range { from, to } => mk(
                ExprKind::Slice {
                    base: Box::new(base),
                    from: Some(from),
                    to,
                },
                span,
            ),
            _ => mk(
                ExprKind::Index {
                    base: Box::new(base),
                    index: Box::new(i),
                },
                span,
            ),
        })
    }

    fn primary(&mut self) -> R<Expr> {
        let span = self.span();
        let tok = match self.tok(0) {
            Some(t) => t.clone(),
            None => return err(span, "expected a value here, found the end"),
        };
        match tok {
            TokenTree::Literal(l) => {
                let s = l.to_string();
                if let Some(n) = number_literal(&s, span)? {
                    self.pos += 1;
                    return Ok(mk(ExprKind::Number(n), span));
                }
                if let Some(r) = regex_literal(&s) {
                    self.pos += 1;
                    return Ok(mk(ExprKind::Regex(r), span));
                }
                if s.starts_with('"') && !s.ends_with('"') {
                    let at = s.rfind('"').map_or(0, |i| i + 1);
                    return err(
                        span,
                        format!(
                            "a text takes no suffix: `{}` after the closing quote (a suffix is \
                             written after a number, as `5km`; book, \"Literals\")",
                            &s[at..]
                        ),
                    );
                }
                if let Some(t) = text_literal(&s, span)? {
                    self.pos += 1;
                    return Ok(mk(ExprKind::Text(t), span));
                }
                err(span, format!("`{s}` is not a number or a text the language knows"))
            }
            TokenTree::Ident(i) => {
                let s = i.to_string();
                // `f"…"` and `t"…"`: a text with holes (section 2)
                if s == "f" || s == "t" {
                    if let Some(TokenTree::Literal(l)) = self.tok(1) {
                        if l.to_string().starts_with('"') {
                            let l = l.clone();
                            self.pos += 2;
                            return holes::template(s == "f", span, &l);
                        }
                    }
                }
                let kind = match s.as_str() {
                    "true" => ExprKind::Bool(true),
                    "false" => ExprKind::Bool(false),
                    "_" => ExprKind::Any,
                    "never" => ExprKind::Never,
                    "id" => ExprKind::Id {
                        shown: self.shown.clone().flatten(),
                        field: self.top_field.clone(),
                    },
                    "match" if !(self.punct_at(1, ':') || self.punct_at(1, ';') || self.punct_at(1, ',')) => {
                        self.pos += 1;
                        return self.match_rest(span);
                    }
                    _ => ExprKind::Name(self.name("a name")?),
                };
                if !matches!(kind, ExprKind::Name(_)) {
                    self.pos += 1;
                }
                Ok(mk(kind, span))
            }
            TokenTree::Punct(p) if p.as_char() == '.' && !self.op2('.', '.') => {
                // `.x`: a field name as a value
                self.pos += 1;
                let name = self.field_name()?;
                let span = join(span, name.span);
                Ok(mk(ExprKind::FieldName(name), span))
            }
            TokenTree::Punct(p) if p.as_char() == '^' => {
                // `^name`, `^^name`: the name the nearest one(s) of that spelling hide
                let mut up = 0u32;
                while self.punct_at(0, '^') {
                    self.pos += 1;
                    up += 1;
                }
                let name = self.name("a name after `^`")?;
                let span = join(span, name.span);
                Ok(mk(ExprKind::Outer { name, up }, span))
            }
            TokenTree::Punct(_) if self.op2('.', '.') => err(
                span,
                "`..` here needs something before it (`0..5`), or belongs inside brackets or braces (`[1, ..rest]`, `{ ..origin }`, `xs[..3]`)",
            ),
            TokenTree::Punct(p) => {
                let instead = match p.as_char() {
                    '!' => ": \"not\" is written `not x`, and \"is not\" `a != b`",
                    '*' => ": there is no `**`; a power is written as a product, `x * x`",
                    '=' => ": a statement is `name: set;`, and whether two values are the same is `a == b`",
                    _ => "",
                };
                err(span, format!("expected a value here, found `{}`{instead}", p.as_char()))
            }
            TokenTree::Group(g) => match g.delimiter() {
                Delimiter::Parenthesis => {
                    let (ts, gspan, close) = self.take_group();
                    let mut sp = self.sub(ts, close);
                    if sp.at_end() {
                        return err(gspan, "empty parentheses: they only group");
                    }
                    let mut e = sp.expr()?;
                    sp.done("in the parentheses")?;
                    e.span = gspan;
                    Ok(e)
                }
                Delimiter::Bracket => {
                    let (ts, gspan, close) = self.take_group();
                    self.sub(ts, close).list_body(gspan)
                }
                Delimiter::Brace => {
                    if self.no_brace {
                        return err(
                            span,
                            "a `{` right after the value a `match` looks at opens the arms: put a struct written there in parentheses",
                        );
                    }
                    let (ts, gspan, close) = self.take_group();
                    self.sub(ts, close).struct_body(gspan)
                }
                Delimiter::None => {
                    let (ts, gspan, close) = self.take_group();
                    let mut sp = self.sub(ts, close);
                    let mut e = sp.expr()?;
                    sp.done("in the group")?;
                    e.span = gspan;
                    Ok(e)
                }
            },
        }
    }

    /// `[ … ]`, with this parser over the tokens inside.
    fn list_body(&mut self, gspan: Span) -> R<Expr> {
        let mut parts: Vec<Part<Expr>> = Vec::new();
        while !self.at_end() {
            if self.punct_at(0, ';') {
                // `[items; n]` (section 4): the members before `;`, `n` times over
                let semi = self.span();
                self.pos += 1;
                if parts.is_empty() {
                    return err(semi, "`[items; n]` needs the members to write out before `;`");
                }
                if self.at_end() {
                    return err(
                        self.span(),
                        "after `;` in brackets comes how many times the members are written: `[0; 4]`, `[Int32; _]`",
                    );
                }
                let count = self.expr()?;
                if !self.at_end() {
                    return err(
                        self.span(),
                        format!(
                            "expected `]` after the count of `[items; n]`, found {}",
                            self.describe()
                        ),
                    );
                }
                let group = list_of_parts(parts, gspan);
                return Ok(mk(
                    ExprKind::Repeat {
                        group: Box::new(group),
                        count: Box::new(count),
                    },
                    gspan,
                ));
            }
            let dots = self.span();
            if self.eat_op2('.', '.') {
                // a `..` with nothing after it (before `,`, `;` or the closing bracket) is
                // any list: `[e, ..]` is `[e, .._]` (section 4)
                if self.at_end() || self.punct_at(0, ',') || self.punct_at(0, ';') {
                    let span = join(dots, self.toks[self.pos - 1].span());
                    parts.push(Part::Spread(mk(ExprKind::Any, span)));
                } else {
                    let r = self.expr()?;
                    parts.push(Part::Spread(r));
                }
            } else {
                let e = self.expr()?;
                if parts.is_empty() && self.is_word("for") {
                    let f = self.for_rest(e)?;
                    return Ok(mk(ExprKind::ListFor(f), gspan));
                }
                parts.push(Part::One(e));
            }
            if !self.eat_comma() && !self.at_end() && !self.punct_at(0, ';') {
                return err(
                    self.span(),
                    format!(
                        "expected `,` between the members of a list, found {}",
                        self.describe()
                    ),
                );
            }
        }
        Ok(list_of_parts(parts, gspan))
    }

    /// `{ … }`, with this parser over the tokens inside.
    fn struct_body(&mut self, gspan: Span) -> R<Expr> {
        let mut entries = Vec::new();
        while !self.at_end() {
            let start = self.span();
            let doc = self.doc_here();
            if self.eat_op2('.', '.') {
                let from = self.expr()?;
                let span = join(start, from.span);
                entries.push(Entry::Copy { from, span });
            } else {
                let e = self.head()?;
                if entries.is_empty() && self.is_word("for") {
                    return err(
                        e.span,
                        "a `for` in braces writes a field for each member, `name: value`: `{ k: v * 2 for k: v in point }`",
                    );
                }
                // `{ name }`: the field `name` and the word `name` around the braces are one
                // value, `name: ^name` (section 3); `{ id }` is `id: id`
                if let Some((n, right)) = pun(&e) {
                    if self.at_end() || self.punct_at(0, ',') {
                        let span = e.span;
                        entries.push(Entry::Statement(Statement {
                            left: Left::Pattern(Pattern {
                                kind: PatternKind::Name(n),
                                span,
                            }),
                            right,
                            span,
                            doc,
                        }));
                        if !self.eat_comma() && !self.at_end() {
                            return err(self.span(), "expected `,` between the fields of a struct");
                        }
                        continue;
                    }
                }
                if !self.colon() && !self.arrow() {
                    let instead = if self.punct_at(0, '=') && !self.op2('=', '=') {
                        ": a field is `name: set`, as a statement is"
                    } else {
                        ""
                    };
                    return err(
                        self.span(),
                        format!(
                            "expected `:` after a field or condition in the braces, found {}{instead}",
                            self.describe()
                        ),
                    );
                }
                let written = e.clone();
                let mut st = self.statement_after(e)?;
                // `{ k: v for … }`: a field for each member, the name `k` read, not written
                if entries.is_empty() && self.is_word("for") {
                    let span = join(written.span, st.right.span);
                    let body = mk(
                        ExprKind::List {
                            items: vec![written, st.right],
                            rest: None,
                        },
                        span,
                    );
                    let mut f = self.for_rest(body)?;
                    f.fields = true;
                    return Ok(mk(ExprKind::StructFor(f), gspan));
                }
                st.doc = doc;
                entries.push(Entry::Statement(st));
            }
            if !self.eat_comma() && !self.at_end() {
                let instead = if self.punct_at(0, ';') {
                    ": `;` ends a statement of the file, and the fields in braces are separated by `,`"
                } else {
                    ""
                };
                return err(
                    self.span(),
                    format!(
                        "expected `,` between the fields of a struct, found {}{instead}",
                        self.describe()
                    ),
                );
            }
        }
        Ok(mk(ExprKind::Struct { entries }, gspan))
    }

    /// `for p in xs, q in ys` after the body, up to the end of the group.
    fn for_rest(&mut self, body: Expr) -> R<For> {
        self.pos += 1; // `for`
        let mut clauses = Vec::new();
        loop {
            if self.at_end() {
                if clauses.is_empty() {
                    return err(self.span(), "expected `pattern in list` after `for`");
                }
                break;
            }
            let start = self.span();
            let e = self.head()?;
            // `k: v in s`: the fields of a struct, each its name and its value
            let mut condition = None;
            if self.colon() {
                self.pos += 1;
                let v = self.expr()?;
                if self.eat_word("in") {
                    let list = self.expr()?;
                    let span = join(start, list.span);
                    let pspan = join(e.span, v.span);
                    // over a list, `x: P` is the member `x` narrowed by `P`
                    let member = to_pattern(Self::binary(BinOp::Both, pspan, e.clone(), v.clone()));
                    clauses.push(Clause {
                        pattern: Pattern {
                            kind: PatternKind::List {
                                items: vec![to_pattern(e), to_pattern(v)],
                                rest: None,
                            },
                            span: pspan,
                        },
                        list,
                        span,
                        fields: true,
                        member: Some(member),
                    });
                    if !self.eat_comma() && !self.at_end() {
                        return err(
                            self.span(),
                            format!("expected `,` between the parts of a `for`, found {}", self.describe()),
                        );
                    }
                    continue;
                }
                let span = join(e.span, v.span);
                condition = Some(Statement {
                    left: left_of(e.clone()),
                    right: v,
                    span,
                    doc: None,
                });
            } else if self.arrow() {
                condition = Some(self.statement_after(e.clone())?);
            }
            if let Some(st) = condition {
                // a condition after the `in` parts: the members kept are those the walk's
                // pattern fits, and that is the one way to choose them
                if clauses.is_empty() {
                    return err(
                        self.span(),
                        format!(
                            "expected `in` after the pattern of `for`, found {}",
                            self.describe()
                        ),
                    );
                }
                return Err(Error::new(
                    "E-SYNTAX",
                    st.span,
                    "a `for` keeps the members its pattern fits, and takes no condition after its `in` parts",
                )
                .with_help(filter_help(&clauses, &st)));
            }
            if self.eat_word("in") {
                let list = self.expr()?;
                let span = join(start, list.span);
                clauses.push(Clause {
                    pattern: to_pattern(e),
                    list,
                    span,
                    fields: false,
                    member: None,
                });
            } else if clauses.is_empty() {
                return err(
                    self.span(),
                    format!(
                        "expected `in` after the pattern of `for`, found {}",
                        self.describe()
                    ),
                );
            } else {
                return err(
                    self.span(),
                    format!(
                        "expected `in` or a condition `value: set` in the `for`, found {}",
                        self.describe()
                    ),
                );
            }
            if !self.eat_comma() && !self.at_end() {
                return err(
                    self.span(),
                    format!(
                        "expected `,` between the parts of a `for`, found {}",
                        self.describe()
                    ),
                );
            }
        }
        if let Some(at) = bare_id(&body) {
            return Err(Error::new(
                "E-ID-KEY",
                at,
                "a bare `id` inside a `for` would be one id for every member: give each member a key of its own with `id[k]`",
            )
            .with_help("write `id[k]` with a key `k` that stays with the member, such as `id[n]` in `[Row: { id: id[n] } for n in …]`"));
        }
        Ok(For {
            body: Box::new(body),
            fields: false,
            clauses,
        })
    }

    /// After `match`: the value looked at, then the arms in braces.
    fn match_rest(&mut self, start: Span) -> R<Expr> {
        let saved = self.no_brace;
        self.no_brace = true;
        let subject = self.expr();
        self.no_brace = saved;
        let subject = subject?;
        if !self.group(Delimiter::Brace) {
            return err(
                self.span(),
                format!(
                    "expected the arms of the `match` in braces, found {}",
                    self.describe()
                ),
            );
        }
        let (ts, gspan, close) = self.take_group();
        let mut sp = self.sub(ts, close);
        let mut arms = Vec::new();
        while !sp.at_end() {
            let pe = sp.expr()?;
            if !sp.eat_op2('=', '>') {
                return err(
                    sp.span(),
                    format!(
                        "expected `=>` after the pattern of an arm, found {}",
                        sp.describe()
                    ),
                );
            }
            let result = sp.expr()?;
            let span = join(pe.span, result.span);
            arms.push(Arm {
                pattern: to_pattern(pe),
                result,
                span,
            });
            if !sp.eat_comma() && !sp.at_end() {
                return err(
                    sp.span(),
                    format!(
                        "expected `,` between the arms of a `match`, found {}",
                        sp.describe()
                    ),
                );
            }
        }
        if arms.is_empty() {
            return err(gspan, "a `match` needs at least one arm");
        }
        Ok(mk(
            ExprKind::Match {
                subject: Box::new(subject),
                arms,
            },
            join(start, gspan),
        ))
    }
}

// ---- patterns ----

/// Whether an expression has the shape of a pattern that takes a value apart (section 4):
/// a name, `_`, `p: set` with `p` of that shape, a list, or a struct of `field: pattern`.
fn takes_apart(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Name(_) | ExprKind::Any | ExprKind::List { .. } | ExprKind::Concat { .. } => {
            true
        }
        ExprKind::Binary {
            op: BinOp::Both,
            left,
            ..
        } => takes_apart(left),
        ExprKind::Struct { entries } => entries.iter().all(|en| {
            matches!(
                en,
                Entry::Statement(Statement {
                    left: Left::Pattern(Pattern {
                        kind: PatternKind::Name(_),
                        ..
                    }),
                    ..
                })
            )
        }),
        _ => false,
    }
}

/// The parts written in brackets as a list: members, then perhaps `..rest` at the end
/// (`ExprKind::List`), or with a `..` before the end (`ExprKind::Concat`).
fn list_of_parts(parts: Vec<Part<Expr>>, span: Span) -> Expr {
    let inner = parts.len().saturating_sub(1);
    if !parts[..inner].iter().any(|p| p.is_spread()) {
        let mut items = Vec::new();
        let mut rest = None;
        for p in parts {
            match p {
                Part::One(e) => items.push(e),
                Part::Spread(e) => rest = Some(Box::new(e)),
            }
        }
        return mk(ExprKind::List { items, rest }, span);
    }
    // the parts as lists: runs of members, and each spread
    let mut lists: Vec<Expr> = Vec::new();
    let mut run: Vec<Expr> = Vec::new();
    for p in &parts {
        match p {
            Part::One(e) => run.push(e.clone()),
            Part::Spread(e) => {
                if !run.is_empty() {
                    lists.push(mk(
                        ExprKind::List {
                            items: std::mem::take(&mut run),
                            rest: None,
                        },
                        span,
                    ));
                }
                lists.push(e.clone());
            }
        }
    }
    if !run.is_empty() {
        lists.push(mk(
            ExprKind::List {
                items: run,
                rest: None,
            },
            span,
        ));
    }
    let walk = spread(lists, span);
    mk(
        ExprKind::Concat {
            parts,
            walk: Box::new(walk),
        },
        span,
    )
}

/// `[a, ..xs, b, ..ys]` with a `..` before the end: short for the walk that writes the
/// members of each part in turn, `[m for part in [[a], xs, [b], ys], m in part]` (section 4).
/// The names it makes cannot be written in a program, so they hide nothing.
fn spread(parts: Vec<Expr>, span: Span) -> Expr {
    let name = |n: &str| Name {
        name: n.to_string(),
        span,
    };
    let (part, member) = ("·part", "·member");
    let walk = |p: &str, list: Expr| Clause {
        pattern: Pattern {
            kind: PatternKind::Name(name(p)),
            span,
        },
        list,
        span,
        fields: false,
        member: None,
    };
    let f = For {
        fields: false,
        body: Box::new(mk(ExprKind::Name(name(member)), span)),
        clauses: vec![
            walk(
                part,
                mk(
                    ExprKind::List {
                        items: parts,
                        rest: None,
                    },
                    span,
                ),
            ),
            walk(member, mk(ExprKind::Name(name(part)), span)),
        ],
    };
    mk(ExprKind::ListFor(f), span)
}

/// An expression read where a pattern stands (an arm, between `for` and `in`, the left of a
/// statement), as that pattern.
pub(crate) fn to_pattern(e: Expr) -> Pattern {
    let span = e.span;
    if !takes_apart(&e) {
        return Pattern {
            kind: PatternKind::Test(e),
            span,
        };
    }
    let kind = match e.kind {
        ExprKind::Name(n) => PatternKind::Name(n),
        ExprKind::Any => PatternKind::Any,
        ExprKind::List { items, rest } => PatternKind::List {
            items: items.into_iter().map(to_pattern).collect(),
            rest: rest.map(|r| Box::new(to_pattern(*r))),
        },
        ExprKind::Concat { parts, .. } => PatternKind::Seq {
            parts: parts
                .into_iter()
                .map(|p| match p {
                    Part::One(e) => Part::One(to_pattern(e)),
                    Part::Spread(e) => Part::Spread(to_pattern(e)),
                })
                .collect(),
        },
        ExprKind::Binary {
            op: BinOp::Both,
            left,
            right,
            ..
        } => PatternKind::Within {
            pattern: Box::new(to_pattern(*left)),
            set: right,
        },
        ExprKind::Struct { entries } => PatternKind::Struct {
            fields: entries
                .into_iter()
                .map(|en| match en {
                    Entry::Statement(Statement {
                        left:
                            Left::Pattern(Pattern {
                                kind: PatternKind::Name(field),
                                ..
                            }),
                        right,
                        span,
                        ..
                    }) => FieldPattern {
                        // `{ x }` as a pattern names the field `x` as `x`
                        pattern: match &right.kind {
                            ExprKind::Outer { name, up: 1 }
                                if name.name == field.name
                                    && right.span.start() == field.span.start() =>
                            {
                                Pattern {
                                    kind: PatternKind::Name(field.clone()),
                                    span: right.span,
                                }
                            }
                            _ => to_pattern(right),
                        },
                        field,
                        span,
                    },
                    _ => unreachable!("checked by takes_apart"),
                })
                .collect(),
        },
        _ => unreachable!("checked by takes_apart"),
    };
    Pattern { kind, span }
}

/// `{ w }` with `w` one word: the field `w`, and what the word means around the braces. A
/// name there is the one the field hides, `^w`; the word `id` is a word of the language,
/// which no field hides, so it is itself.
fn pun(e: &Expr) -> Option<(Name, Expr)> {
    match &e.kind {
        ExprKind::Name(n) => Some((n.clone(), mk(ExprKind::Outer { name: n.clone(), up: 1 }, e.span))),
        ExprKind::Id { .. } => Some((id_field(e.span), e.clone())),
        _ => None,
    }
}

/// The field `id`, where a struct's own id is kept (`{ id }`).
fn id_field(span: Span) -> Name {
    Name {
        name: "id".to_string(),
        span,
    }
}

/// The left of a statement: a pattern when it has that shape, otherwise a condition. The
/// word `id` there is the field `id` (`{ id: Id }`), as any word after `.` is a field.
fn left_of(e: Expr) -> Left {
    if let ExprKind::Id { .. } = e.kind {
        return Left::Pattern(Pattern {
            kind: PatternKind::Name(id_field(e.span)),
            span: e.span,
        });
    }
    let p = to_pattern(e);
    match p.kind {
        PatternKind::Test(e) => Left::Condition(e),
        _ => Left::Pattern(p),
    }
}

// ---- literals ----

/// A number written out (book, "Literals"): decimal digits, `_` between them, an optional
/// `.` and more digits, then an optional suffix, a word written straight after. `None` when
/// the literal is not a number. Only the shape is read here; the value is made by the
/// literal maker the evaluator finds for the suffix.
fn number_literal(s: &str, span: Span) -> R<Option<NumberLit>> {
    if !s.starts_with(|c: char| c.is_ascii_digit()) {
        return Ok(None);
    }
    let knows = "write decimal digits, with a decimal point if needed";
    if s.len() > 2 && s.starts_with('0') && matches!(&s[1..2], "x" | "o" | "b") {
        let base = match &s[1..2] {
            "x" => "hexadecimal",
            "o" => "octal",
            _ => "binary",
        };
        return err(
            span,
            format!("`{s}` is not a number the language knows: a {base} number is not written here; {knows}"),
        );
    }
    let digits = |from: usize| {
        from + s[from..]
            .bytes()
            .take_while(|b| b.is_ascii_digit() || *b == b'_')
            .count()
    };
    let mut end = digits(0);
    if s[end..].starts_with('.') {
        let after = digits(end + 1);
        if after == end + 1 {
            return err(span, format!("`{s}` is not a number the language knows: {knows}"));
        }
        end = after;
    }
    let rest = &s[end..];
    if let Some(e) = rest.strip_prefix(['e', 'E']) {
        if e.starts_with(|c: char| c.is_ascii_digit() || c == '+' || c == '-') {
            return err(
                span,
                format!("`{s}` is not a number the language knows: an exponent is not written here; {knows}, as `100_000`, and a suffix does not start with `e` and a digit"),
            );
        }
    }
    let suffix = match rest {
        "" => None,
        r if r.starts_with(|c: char| c.is_alphabetic() || c == '_') => Some(Name {
            name: r.to_string(),
            span,
        }),
        _ => return err(span, format!("`{s}` is not a number the language knows: {knows}")),
    };
    Ok(Some(NumberLit {
        text: s[..end].to_string(),
        suffix,
    }))
}

/// The text of a doc comment as Rust's tokenizer writes it, `[doc = "…"]`: the line
/// without the one space usually written after `///`. `None` for any other group.
fn doc_text(t: &TokenTree) -> Option<String> {
    let TokenTree::Group(g) = t else { return None };
    if g.delimiter() != Delimiter::Bracket {
        return None;
    }
    let ts: Vec<TokenTree> = g.stream().into_iter().collect();
    match ts.as_slice() {
        [TokenTree::Ident(i), TokenTree::Punct(eq), TokenTree::Literal(l)]
            if i == "doc" && eq.as_char() == '=' =>
        {
            let text = text_literal(&l.to_string(), l.span()).ok()??;
            // a `/** … */` block is several lines; each line loses the one space too
            Some(
                text.split('\n')
                    .map(|line| line.strip_prefix(' ').unwrap_or(line))
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        }
        _ => None,
    }
}

/// Text in double quotes (or a raw string). `None` when the literal is not text.
/// `r"…"` (or `r#"…"#`): a regex, its text as written. `None` when the literal is not one.
fn regex_literal(s: &str) -> Option<String> {
    if s.starts_with("r\"") || s.starts_with("r#") {
        let hashes = s[1..].bytes().take_while(|c| *c == b'#').count();
        return Some(s[2 + hashes..s.len() - 1 - hashes].to_string());
    }
    None
}

fn text_literal(s: &str, span: Span) -> R<Option<String>> {
    if s.starts_with('"') {
        return Ok(Some(crate::unescape(&s[1..s.len() - 1], span)?));
    }
    if s.starts_with("r\"") || s.starts_with("r#") {
        let hashes = s[1..].bytes().take_while(|c| *c == b'#').count();
        return Ok(Some(s[2 + hashes..s.len() - 1 - hashes].to_string()));
    }
    Ok(None)
}

/// What to write for a condition after the `in` parts of a `for` (`x % 2: 0`): the same test
/// as a pattern on the member walked (`x: % 2 == 0 in xs`), when the condition tests the
/// name the last walk makes; otherwise the two ways a pattern says it.
fn filter_help(clauses: &[Clause], st: &Statement) -> String {
    let general = "write the test as the pattern of what is walked: `[x for x: % 2 == 0 in xs]`, \
`[v for \"body\": v in s]`, `[e for e: { done: false } in items]`; a later pattern \
may read an earlier walked name: `for a in xs, b: > a in ys`; any other test is a pattern \
on a list that holds its result: `[x for [x, true] in [[x, test] for x in xs]]`";
    let Some(Clause { pattern, list, .. }) = clauses.last() else {
        return general.to_string();
    };
    let PatternKind::Name(x) = &pattern.kind else {
        return general.to_string();
    };
    let Left::Condition(l) = &st.left else {
        return general.to_string();
    };
    let Some(rest) = without_subject(l, &x.name) else {
        return general.to_string();
    };
    let rest = rest.trim_start().to_string();
    let test = match (&l.kind, &st.right.kind) {
        (ExprKind::Binary { op: BinOp::Compare(_), .. }, ExprKind::Bool(true)) => rest,
        (ExprKind::Binary { op: BinOp::Compare(c), right, .. }, ExprKind::Bool(false)) => {
            let not = match c {
                Compare::Eq => Compare::Ne,
                Compare::Ne => Compare::Eq,
                Compare::Lt => Compare::Ge,
                Compare::Le => Compare::Gt,
                Compare::Gt => Compare::Le,
                Compare::Ge => Compare::Lt,
            };
            let ExprKind::Binary { left, .. } = &l.kind else { unreachable!() };
            let Some(lhs) = without_subject(left, &x.name) else {
                return general.to_string();
            };
            format!("{} {} {}", lhs.trim_start(), not.text(), plain(right)).trim_start().to_string()
        }
        (ExprKind::Binary { op: BinOp::Compare(_), .. }, _) => return general.to_string(),
        (_, r) if matches!(r, ExprKind::Number(_) | ExprKind::Text(_) | ExprKind::Bool(_) | ExprKind::Name(_)) => {
            format!("{rest} == {}", plain(&st.right))
        }
        _ => return general.to_string(),
    };
    format!(
        "write the test as the pattern of what is walked: `for {}: {test} in {}`",
        x.name,
        plain(list)
    )
}

/// `e` written without its first operand, when that is the name `x` (`x.len > 2` is
/// `.len > 2`, `x % 2` is `% 2`): the test with its subject left out.
fn without_subject(e: &Expr, x: &str) -> Option<String> {
    match &e.kind {
        ExprKind::Name(n) if n.name == x => Some(String::new()),
        ExprKind::Field { base, name } => Some(format!("{}.{}", without_subject(base, x)?, name.name)),
        ExprKind::Binary { op, left, right, .. } if !matches!(op, BinOp::Both | BinOp::Either | BinOp::And | BinOp::Or | BinOp::Otherwise) => {
            Some(format!("{} {} {}", without_subject(left, x)?, op.text(), plain(right)))
        }
        _ => None,
    }
}

/// An expression as text, without the parentheses `Display` puts around every group.
fn plain(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Binary { op: BinOp::Both, left, right, .. } => format!("{}: {}", plain(left), plain(right)),
        ExprKind::Binary { op, left, right, .. } => format!("{} {} {}", plain(left), op.text(), plain(right)),
        ExprKind::Field { base, name } => format!("{}.{}", plain(base), name.name),
        _ => e.to_string(),
    }
}

/// Where an `id` is written in `e` without a key (`id`, not `id[k]`): inside a `for`, one id
/// for every member, which does not build (book, "Identity").
fn bare_id(e: &Expr) -> Option<Span> {
    let mut keyed: Vec<*const Expr> = Vec::new();
    let mut bare: Vec<(*const Expr, Span)> = Vec::new();
    e.each(&mut |x| match &x.kind {
        ExprKind::Index { base, .. } if matches!(base.kind, ExprKind::Id { .. }) => {
            keyed.push(&**base as *const Expr)
        }
        ExprKind::Id { .. } => bare.push((x as *const Expr, x.span)),
        _ => {}
    });
    bare.into_iter().find(|(p, _)| !keyed.contains(p)).map(|(_, s)| s)
}
