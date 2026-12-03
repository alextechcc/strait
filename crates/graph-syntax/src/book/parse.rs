//! The parser of the book's notation. Input is Rust tokens, so comments are already gone and
//! brackets, braces and parentheses arrive as groups. Doc comments are not gone: Rust's
//! tokenizer turns `/// text` into `#[doc = " text"]` and `//! text` into `#![doc = " text"]`.
//! They are taken out of the tokens before anything is read (`Parser::new`), so they stand
//! nowhere in the grammar and change no meaning (section 2, "Doc comments"); the `///` lines
//! just before a statement or a field are kept on it, and every `//!` line on the file.
//!
//! The operators, how tightly each binds and which way a chain groups are the tables of
//! `operators` (the prelude states the same, `operators` in `graphlang.graph`, and a test
//! checks the two agree): expressions are read by climbing their ranks (`climb`), and each
//! symbol is the longest of `operators::SYMBOLS` its characters spell.

use super::ast::*;
use super::operators::{self, Associativity, Fixity};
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
    }
    for item in &items {
        if let Item::Statement(s) = item {
            let mut at = None;
            s.each_expr(&mut |e| key_walk_as_value(e, &mut at));
            if let Some(span) = at {
                return Err(key_walk_error(span));
            }
        }
    }
    let lines = p.file_docs.borrow();
    let doc = (!lines.is_empty()).then(|| lines.join("\n"));
    Ok(Program { items, doc, silences: Vec::new(), parts: Vec::new() })
}

/// `{ e for … }` and `{ k: v for … }`, a walk written in braces (refused since OPEN_QUESTIONS
/// 145): the members a walk gives a struct are written after the struct's name.
fn struct_walk_error(span: Span, key: &Expr, value: Option<&Expr>) -> Error {
    // (as written: the parentheses `Display` puts around an operator's group left off the whole)
    let plain = |e: &Expr| match &e.kind {
        ExprKind::Binary { .. } => e.to_string().strip_prefix('(').and_then(|t| t.strip_suffix(')')).map(str::to_string).unwrap_or_else(|| e.to_string()),
        _ => e.to_string(),
    };
    let (key, value) = match value {
        Some(v) => (plain(key), plain(v)),
        None => ("k".to_string(), "v".to_string()),
    };
    Error::new("E-SYNTAX", span, "a walk gives a struct its members after the struct's name, not in braces").with_help(format!(
        "write `name[{key} for …]: {value}`, a statement or a field; in braces with no name of their own, `{{ self[{key} for …]: {value} }}`"
    ))
}

/// A walk in a key anywhere but a statement's left (`x[k for p in xs]` read as a value): the
/// first such place. On a statement's left the walk gives the keys (`name[k for p in xs]: v`)
/// and is no index any more; anywhere else a key is one value, and a list made by a walk is
/// written in brackets of its own, `x[[k for p in xs]]` (OPEN_QUESTIONS 153).
fn key_walk_as_value(e: &Expr, at: &mut Option<Span>) {
    if at.is_none() {
        if let ExprKind::Index { index, .. } = &e.kind {
            if matches!(&index.kind, ExprKind::ListFor(f) if f.fields) {
                *at = Some(index.span);
            }
        }
    }
}

fn key_walk_error(span: Span) -> Error {
    Error::new(
        "E-SYNTAX",
        span,
        "a walk in a key gives the keys on a statement's left (`name[k for p in xs]: v`), and is read nowhere else",
    )
    .with_help("a key that is a list made by a walk is written in brackets of its own: `x[[k for p in xs]]`")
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
    let mut at = None;
    e.each(&mut |x| key_walk_as_value(x, &mut at));
    if let Some(span) = at {
        return Err(key_walk_error(span));
    }
    Ok(e)
}

fn join(a: Span, b: Span) -> Span {
    a.join(b).unwrap_or(a)
}

fn mk(kind: ExprKind, span: Span) -> Expr {
    Expr { kind, span }
}

/// The symbol (`operators::SYMBOLS`) the tokens `toks` begin with: the longest one their
/// punctuation spells, each character but the last written straight before the next.
fn symbol_at(toks: &[TokenTree]) -> Option<&'static str> {
    let Some(TokenTree::Punct(first)) = toks.first() else {
        return None;
    };
    let first = first.as_char();
    let punct_at = |k: usize, c: char| matches!(toks.get(k), Some(TokenTree::Punct(p)) if p.as_char() == c);
    let joint_at = |k: usize| matches!(toks.get(k), Some(TokenTree::Punct(p)) if p.spacing() == Spacing::Joint);
    let mut best: Option<&'static str> = None;
    for s in operators::SYMBOLS {
        if !s.starts_with(first) || best.is_some_and(|b| b.len() >= s.len()) {
            continue;
        }
        let n = s.chars().count();
        let spelt = s.chars().enumerate().all(|(k, c)| punct_at(k, c) && (k + 1 == n || joint_at(k)));
        if spelt {
            best = Some(s);
        }
    }
    best
}

struct Parser {
    toks: Vec<TokenTree>,
    /// The symbol each token begins (`operators::SYMBOLS`, `sym`), worked out once for each
    /// token: the parser asks it at a token many times over.
    syms: Vec<Option<&'static str>>,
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
            syms: Vec::new(),
            pos: 0,
            docs: Default::default(),
            file_docs: Default::default(),
            end,
            no_brace: false,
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
        let mut all: Vec<TokenTree> = ts.into_iter().collect();
        self.toks.reserve(all.len());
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
            // (each token is looked at once more, as the doc comment before a later one: a
            // `#` and what follows it, never a token already kept)
            let t = std::mem::replace(&mut all[i], TokenTree::Punct(proc_macro2::Punct::new('#', Spacing::Alone)));
            self.toks.push(t);
            i += 1;
        }
        self.syms = (0..self.toks.len()).map(|k| symbol_at(&self.toks[k..])).collect();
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
            syms: Vec::new(),
            pos: 0,
            docs: Default::default(),
            file_docs: self.file_docs.clone(),
            end,
            no_brace: false,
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
    /// The symbol at the cursor (`operators::SYMBOLS`): the longest one its punctuation
    /// spells, each character but the last written straight before the next. `<=` is one
    /// symbol, `< =` two, and `->` is not `-`.
    fn sym(&self) -> Option<&'static str> {
        self.syms.get(self.pos).copied().flatten()
    }
    /// Whether the symbol at the cursor is `text`, one of `operators::SYMBOLS`.
    fn at(&self, text: &str) -> bool {
        debug_assert!(operators::SYMBOLS.contains(&text), "`{text}` is not one of the symbols");
        self.sym() == Some(text)
    }
    /// Takes the symbol `text` when it is at the cursor.
    fn eat(&mut self, text: &str) -> bool {
        if self.at(text) {
            self.pos += text.chars().count();
            true
        } else {
            false
        }
    }
    fn is_word(&self, w: &str) -> bool {
        // (compared with the identifier as written, `r#` and all, without making a text)
        matches!(self.tok(0), Some(TokenTree::Ident(i)) if i == w)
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
        // (the parser never goes back, so the group is moved out, a `#` with its place left
        // where it was: its tokens are then the parser's own, not copied)
        let TokenTree::Group(g) = &self.toks[self.pos] else { unreachable!("take_group without a group") };
        let mut left = proc_macro2::Punct::new('#', Spacing::Alone);
        left.set_span(g.span());
        let TokenTree::Group(g) = std::mem::replace(&mut self.toks[self.pos], TokenTree::Punct(left)) else { unreachable!() };
        self.pos += 1;
        let (span, close) = (g.span(), g.span_close());
        let ts = g.stream();
        drop(g);
        (ts, span, close)
    }
    fn eat_comma(&mut self) -> bool {
        self.eat(",")
    }
    /// A single `:` (not `::`).
    fn colon(&self) -> bool {
        self.at(":")
    }
    fn arrow(&self) -> bool {
        self.at("->")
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
            Some(TokenTree::Punct(_)) if self.at("=") => {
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
                    name: crate::book::Sym::from(s.strip_prefix("r#").unwrap_or(&s).to_string()),
                    span,
                })
            }
            _ => err(
                self.span(),
                format!("expected {what}, found {}", self.describe()),
            ),
        }
    }

    /// Whether the cursor is at a word of the language written as a statement's name,
    /// straight before its `:` (`{ for: "email" }`), or before the key of a rule (`or[…]: …`,
    /// a word that cannot begin a value): there it is a name, as any word after `.` is
    /// (`x.for`). (`id` is a name there already: `left_of`.)
    fn at_word_name(&self) -> bool {
        let colon_at = |i: usize| self.punct_at(i, ':') && !(self.joint_at(i) && self.punct_at(i + 1, ':'));
        let word = matches!(self.tok(0), Some(TokenTree::Ident(i)) if i != "id" && RESERVED.iter().any(|r| i == r));
        let keyed = matches!(self.tok(0), Some(TokenTree::Ident(i)) if !matches!(i.to_string().as_str(), "match" | "never" | "not" | "in" | "for" | "include"))
            && matches!(self.tok(1), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Bracket)
            && colon_at(2);
        word && (colon_at(1) || keyed)
    }

    /// What a statement narrows: a word of the language before its `:` (`at_word_name`), or
    /// what stands before its first `:`.
    fn statement_head(&mut self) -> R<Expr> {
        if self.at_word_name() {
            let Some(TokenTree::Ident(i)) = self.tok(0) else { unreachable!() };
            let (name, span) = (i.to_string(), i.span());
            self.pos += 1;
            // (and the key of a rule after it, `or[…]`)
            return self.climb_rest(mk(ExprKind::Name(Name { name: crate::book::Sym::from(name), span }), span), operators::rank(":") + 1);
        }
        self.head()
    }

    // ---- items ----

    fn item(&mut self) -> R<Item> {
        let start = self.span();
        if self.at_word_name() {
            let s = self.statement()?;
            self.end_item("the statement")?;
            return Ok(Item::Statement(s));
        }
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
            // `export` is gone (OPEN_QUESTIONS 79): what Rust sees of a name, and the Rust type
            // that keeps its values, are settings of the name, in its `build`
            let name = self.name("the name after `export`")?;
            let n = &name.name;
            let visible = format!("{n}.build.visible: true;");
            if self.colon() {
                return Err(Error::new(
                    "E-SYNTAX",
                    join(start, name.span),
                    format!("`export` is not part of the language: Rust sees a name whose `build` says so, `{visible}`"),
                )
                .with_help(format!("write the definition without `export`, `{n}: …;`, and then `{visible}`")));
            }
            let path = self.rust_path()?;
            let end = self.end_item("the `export`")?;
            let span = join(start, end);
            let (message, text) = match &path {
                None => (
                    format!("`export` is not part of the language: Rust sees a name whose `build` says so, `{visible}`"),
                    visible.clone(),
                ),
                Some(p) => {
                    let text = p.text.replace(" :: ", "::").replace(":: ", "::").replace(" <", "<").replace("< ", "<").replace(" >", ">").replace(" ,", ",");
                    let rust = format!("{n}.build.rust: {text:?};");
                    (
                        format!("`export` is not part of the language: the Rust type that keeps a set's values is a setting of it, `{rust}`, and Rust sees a name whose `build` says so, `{visible}`"),
                        format!("{rust} {visible}"),
                    )
                }
            };
            return Err(Error::new("E-SYNTAX", span, message)
                .with_help(format!("write `{text}`"))
                .with_fix(crate::Fix { at: span, text, insert: false, remove_comma: false }));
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
                if !self.eat("=>") {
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
        if self.eat(";") {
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
        if !self.at("=") {
            return Ok(None);
        }
        self.pos += 1;
        let first = self.span();
        let mut toks = Vec::new();
        while !self.at_end() && !self.at(";") {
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
        let first = self.statement_head()?;
        self.statement_after(first)
    }

    /// The rest of a statement whose first expression has been read.
    fn statement_after(&mut self, first: Expr) -> R<Statement> {
        if self.colon() {
            // `name[key]: value`: a rule of `name`, short for `name: { [key]: value }`
            // (OPEN_QUESTIONS 143 (d))
            let (first, key) = match first.kind {
                ExprKind::Index { base, index } if rule_owner(&base) => (*base, Some(*index)),
                kind => (Expr { kind, span: first.span }, None),
            };
            let right = self.value_after_colon(&first)?;
            let span = join(first.span, right.span);
            let right = match key {
                // `by_name[p.name for p in people]: p.age`: one key for each member walked, the
                // walk it is, a member for each
                Some(Expr { kind: ExprKind::ListFor(f), .. }) if f.fields => {
                    if let Some(at) = bare_id(&right) {
                        return Err(Error::new(
                            "E-ID-KEY",
                            at,
                            "a bare `id` inside a `for` would be one id for every member: give each member a key of its own with `id[k]`",
                        )
                        .with_help("write `id[k]` with a key `k` that stays with the member, such as `id[n]` in `[Row: { id: id[n] } for n in …]`"));
                    }
                    let body_span = join(f.body.span, right.span);
                    let body = mk(ExprKind::List { items: vec![*f.body, right], rest: None }, body_span);
                    mk(ExprKind::StructFor(For { body: Box::new(body), fields: true, clauses: f.clauses }), span)
                }
                Some(key) => mk(
                    ExprKind::Struct {
                        entries: vec![Entry::Rule(std::rc::Rc::new(Rule {
                            key: to_pattern(key),
                            value: right,
                            span,
                            doc: None,
                            after_name: true,
                        }))],
                    },
                    span,
                ),
                None => right,
            };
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

    /// At the `:` of a statement (or a rule) whose left is `first`: the value after it.
    fn value_after_colon(&mut self, first: &Expr) -> R<Expr> {
        self.pos += 1;
        // an `id` is shown by the name of the outermost statement it is written in, and
        // an `id[k]` by the field of it as well
        let outer = self.shown.is_none();
        if outer {
            self.shown = Some(match &first.kind {
                ExprKind::Name(n) => Some(n.name.to_string()),
                _ => None,
            });
        }
        let field = self.top_field.clone();
        if self.depth == 1 {
            self.top_field = match &first.kind {
                ExprKind::Name(n) => Some(n.name.to_string()),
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
        right
    }

    // ---- expressions, by the operator tables (`operators`) ----

    /// An expression: a chain `a: b: c`, which narrows `a` by `b` and then by `c`. `:` is
    /// the loosest operator, looser than `|`: `(Int: >= 0) | Str`.
    fn expr(&mut self) -> R<Expr> {
        self.climb(operators::rank(":"))
    }

    /// The thing a statement, a field or a `for` narrows: what stands before its first `:`.
    fn head(&mut self) -> R<Expr> {
        self.climb(operators::rank(":") + 1)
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

    /// The operator of `table` at the cursor: its symbol, or the word written there.
    fn op_here(&self, table: &'static [Fixity]) -> Option<&'static Fixity> {
        match self.sym() {
            Some(s) => operators::find(table, s),
            None => match self.tok(0) {
                Some(TokenTree::Ident(i)) => table.iter().find(|f| i == f.text),
                _ => None,
            },
        }
    }

    /// The binary operator at the cursor (`operators::BINARY`).
    fn binary_here(&self) -> Option<&'static Fixity> {
        self.op_here(operators::BINARY)
    }

    /// The prefix operator at the cursor (`operators::PREFIX`).
    fn prefix_here(&self) -> Option<&'static Fixity> {
        self.op_here(operators::PREFIX)
    }

    /// Takes the operator `f` at the cursor.
    fn take_op(&mut self, f: &Fixity) {
        self.pos += if f.text.chars().all(|c| c.is_ascii_alphabetic()) {
            1
        } else {
            f.text.chars().count()
        };
    }

    /// An expression whose operators bind at least as tightly as `min` (precedence
    /// climbing over `operators::BINARY`): `climb(1)` is a whole expression.
    fn climb(&mut self, min: u8) -> R<Expr> {
        let e = self.operand(min)?;
        self.climb_rest(e, min)
    }

    /// What an operator binding at least as tightly as `min` stands beside: a value, after
    /// any prefix operators that bind as tightly (`not` is looser than `==`, so `a == not b`
    /// is refused), or, where a comparison may begin, a test with its subject left out.
    fn operand(&mut self, min: u8) -> R<Expr> {
        if min <= operators::rank("==") && self.at_section() {
            return self.section();
        }
        let s = self.span();
        match self.prefix_here() {
            Some(p) if p.rank >= min => self.prefixed(p, s),
            _ => self.primary(),
        }
    }

    /// The prefix operator `p` at the cursor and its operand: read at its own rank when it
    /// may stand before another of its rank (`not not a`), one rank tighter when not (a
    /// bound's operand is a range: `in 0..=9`).
    fn prefixed(&mut self, p: &'static Fixity, s: Span) -> R<Expr> {
        if p.text == "-" {
            // A minus sign written straight before a number is part of it (section 2).
            if let Some(TokenTree::Literal(l)) = self.tok(1) {
                if s.end() == l.span().start() {
                    let (text, ls) = (l.to_string(), l.span());
                    if let Some(mut n) = number_literal(&text, ls)? {
                        self.pos += 2;
                        n.text.insert(0, '-');
                        let e = mk(ExprKind::Number(n), join(s, ls));
                        return self.climb_rest(e, p.rank);
                    }
                }
            }
        }
        self.take_op(p);
        let inner = match p.associativity {
            Associativity::Right => p.rank,
            _ => p.rank + 1,
        };
        let v = Box::new(self.climb(inner)?);
        let span = join(s, v.span);
        let kind = match p.text {
            "not" => ExprKind::Not(v),
            "-" => ExprKind::Neg(v),
            "in" => ExprKind::In(v),
            t => ExprKind::Bound {
                op: compare_of(t),
                op_span: s,
                value: v,
            },
        };
        Ok(mk(kind, span))
    }

    /// The operators after `e` that bind at least as tightly as `min`. After an operator,
    /// only those that bind no more tightly than it follow: a tighter one would have been
    /// read into its right side, so after `1..` (a range with no end) `+ 2` is refused.
    fn climb_rest(&mut self, mut e: Expr, min: u8) -> R<Expr> {
        let mut max = u8::MAX;
        loop {
            if self.at("||") {
                return err(self.span(), "`||` is not part of the language: `|` is what is in either, `or` combines Bools");
            }
            if self.at("??") {
                return err(self.span(), "`??` is not part of the language: a default is given with `or`, `xs[0] or 0`, which gives the right where the left is a `Failure` such as `None`");
            }
            if self.at("&&") {
                return err(self.span(), "`&&` is not part of the language: `:` narrows, `and` combines Bools");
            }
            if self.at("&") {
                // `&` is gone (`:` is the one narrowing operator): it is refused where it
                // stood, just looser than `|`, with the `:` form as help
                if min > operators::rank("|") + 1 {
                    return Ok(e);
                }
                let s = self.span();
                self.pos += 1;
                let r = self.climb(operators::rank("|") + 1)?;
                return Err(Error::new(
                    "E-SYNTAX",
                    s,
                    "`&` is not part of the language: `:` narrows, `Room: { w: 3 }`",
                )
                .with_help(format!(
                    "write `{}: {}` (in parentheses beside a `|`: `:` is looser than `|`)",
                    plain(&e),
                    plain(&r)
                )));
            }
            let post = |t: &str| operators::find(operators::POSTFIX, t).map_or(0, |f| f.rank);
            if self.at(".") && post(".") >= min && post(".") <= max {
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
                continue;
            }
            if self.group(Delimiter::Bracket) && post("[") >= min && post("[") <= max {
                let (ts, gspan, close) = self.take_group();
                let span = join(e.span, gspan);
                e = self.index(e, ts, gspan, close, span)?;
                continue;
            }
            let Some(f) = self.binary_here() else {
                return Ok(e);
            };
            if f.rank < min || f.rank > max {
                return Ok(e);
            }
            e = self.apply_binary(e, f)?;
            max = f.rank;
            if f.associativity == Associativity::Non {
                if self.binary_here().is_some_and(|g| g.rank == f.rank) {
                    return err(
                        self.span(),
                        "a range has one `..`; put parentheses around a range used inside another",
                    );
                }
            }
        }
    }

    /// The binary operator `f` at the cursor, with `e` on its left: its right side, and the
    /// node it makes.
    fn apply_binary(&mut self, e: Expr, f: &'static Fixity) -> R<Expr> {
        let s = self.span();
        match f.text {
            ".." | "..=" => {
                // (both dots: a range with no end ends there)
                let dots = join(s, self.toks[self.pos + 1].span());
                let eq = self.tok(2).map(|t| t.span());
                self.take_op(f);
                let to = if f.text == "..=" {
                    Some(Box::new(self.inclusive_end(eq.unwrap_or(dots))?))
                } else if self.starts_operand() {
                    Some(Box::new(self.climb(f.rank + 1)?))
                } else {
                    None
                };
                let span = join(e.span, to.as_ref().map(|t| t.span).unwrap_or(dots));
                Ok(mk(
                    ExprKind::Range {
                        from: Box::new(e),
                        to,
                    },
                    span,
                ))
            }
            "is" => {
                // `x is P`: any pattern, read at the rank of the comparisons
                self.take_op(f);
                let p = self.is_pattern()?;
                let span = join(e.span, p.span);
                Ok(mk(
                    ExprKind::Is {
                        value: Box::new(e),
                        pattern: Box::new(to_pattern(p)),
                    },
                    span,
                ))
            }
            t => {
                self.take_op(f);
                let r = self.climb(f.rank + 1)?;
                Ok(Self::binary(binop_of(t), s, e, r))
            }
        }
    }

    /// Whether the cursor is at a test with its subject left out (`% 2 == 0`,
    /// `.len <= 80`): an operator of arithmetic other than `-` (which is a minus sign), or a
    /// field read followed by more of the test. `.x` alone is a field name as a value.
    fn at_section(&self) -> bool {
        if self.at("%") || self.at("*") || self.at("/") || self.at("+") {
            return true;
        }
        if self.at(".") {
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

    /// A test with its subject left out: the subject, what is done to it (`% 2`, `.len`,
    /// `* 2 + 1`: the operators tighter than a range), then its comparisons.
    fn section(&mut self) -> R<Expr> {
        let s = self.span();
        let subject = mk(ExprKind::Subject, s);
        let mut e = self.climb_rest(subject, operators::rank("..") + 1)?;
        let cmp = operators::rank("==");
        while let Some(f) = self.binary_here().filter(|f| f.rank == cmp) {
            e = self.apply_binary(e, f)?;
        }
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
        Ok(mk(ExprKind::Section(Box::new(e)), span))
    }

    /// The pattern after `is`: a bound (`< 4`), `in xs`, or a value at the rank above the
    /// comparisons.
    fn is_pattern(&mut self) -> R<Expr> {
        let cmp = operators::rank("==");
        let s = self.span();
        match self.prefix_here() {
            Some(p) if p.rank == cmp => self.prefixed(p, s),
            _ => self.climb(cmp + 1),
        }
    }

    /// The end of `a..=b`, which is short for `a..b + 1` (section 4): the end written, and
    /// one more: `1..=10` is `1..10 + 1` (the parser works nothing out; book, "Literals").
    /// `eq` is where the `=` is written; the cursor is after it.
    fn inclusive_end(&mut self, eq: Span) -> R<Expr> {
        if !self.starts_operand() {
            return err(
                eq,
                "`..=` needs an end: `a..=b` is the whole numbers from `a` up to and including `b`",
            );
        }
        let b = self.climb(operators::rank("..") + 1)?;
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
            Some(TokenTree::Punct(_)) => self.at("-") || self.at(".") || self.at("^"),
        }
    }
    /// The word after `.`: any identifier, words of the language included (`v.type`), or a
    /// quoted name (`v."data-row"`).
    fn field_name(&mut self) -> R<Name> {
        match self.tok(0) {
            Some(TokenTree::Ident(i)) => {
                let s = i.to_string();
                let span = i.span();
                self.pos += 1;
                Ok(Name {
                    name: crate::book::Sym::from(s.strip_prefix("r#").unwrap_or(&s).to_string()),
                    span,
                })
            }
            // a quoted name, `x."data-row"`
            Some(TokenTree::Literal(l)) if l.to_string().starts_with('"') => {
                let span = l.span();
                let Some(name) = text_literal(&l.to_string(), span)? else {
                    return err(span, format!("expected a field name after `.`, found {}", self.describe()));
                };
                self.pos += 1;
                Ok(Name { name: crate::book::Sym::from(name), span })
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
        if sp.at("..") || sp.at("..=") {
            // `xs[..3]`
            let inclusive = sp.at("..=");
            let eq = sp.tok(2).map(|t| t.span()).unwrap_or(gspan);
            sp.pos += if inclusive { 3 } else { 2 };
            if !inclusive && sp.at_end() {
                return err(gspan, "`xs[..]` is the whole list: write `xs`");
            }
            let to = if inclusive {
                sp.inclusive_end(eq)?
            } else {
                sp.climb(operators::rank("..") + 1)?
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
        // `name[k for p in xs]`: the keys a walk gives (OPEN_QUESTIONS 145), marked by `fields`
        // apart from a list a walk makes written as the key, `x[[k for p in xs]]`
        let i = if sp.is_word("for") {
            let mut f = sp.for_rest(i)?;
            f.fields = true;
            mk(ExprKind::ListFor(f), gspan)
        } else {
            i
        };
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
                // `f"…"`: a text with holes (section 2)
                if s == "f" {
                    if let Some(TokenTree::Literal(l)) = self.tok(1) {
                        if l.to_string().starts_with('"') {
                            let l = l.clone();
                            self.pos += 2;
                            return holes::template(span, &l);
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
            TokenTree::Punct(_) if self.at(".") => {
                // `.x`: a field name as a value
                self.pos += 1;
                let name = self.field_name()?;
                let span = join(span, name.span);
                Ok(mk(ExprKind::FieldName(name), span))
            }
            TokenTree::Punct(_) if self.at("^") => {
                // `^name`, `^^name`: the name the nearest one(s) of that spelling hide
                let mut up = 0u32;
                while self.at("^") {
                    self.pos += 1;
                    up += 1;
                }
                let name = self.name("a name after `^`")?;
                let span = join(span, name.span);
                Ok(mk(ExprKind::Outer { name, up }, span))
            }
            TokenTree::Punct(_) if self.at("..") || self.at("..=") => err(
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
            if self.at(";") {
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
            if self.eat("..") {
                // a `..` with nothing after it (before `,`, `;` or the closing bracket) is
                // any list: `[e, ..]` is `[e, .._]` (section 4)
                if self.at_end() || self.at(",") || self.at(";") {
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
            if !self.eat_comma() && !self.at_end() && !self.at(";") {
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
            if self.eat("..") {
                let from = self.expr()?;
                let span = join(start, from.span);
                entries.push(Entry::Copy { from, span });
            } else {
                let e = self.statement_head()?;
                if entries.is_empty() && self.is_word("for") {
                    return Err(struct_walk_error(gspan, &e, None));
                }
                // `{ name }`: the field `name` and the word `name` around the braces are one
                // value, `name: ^name` (section 3); `{ id }` is `id: id`
                if let Some((n, right)) = pun(&e) {
                    if self.at_end() || self.at(",") {
                        let span = e.span;
                        entries.push(Entry::statement(Statement {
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
                    let instead = if self.at("=") {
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
                // `{ k: v for … }`, the walk in braces OPEN_QUESTIONS 145 replaced: the walk is
                // written after a name, `name[k for …]: v`
                if entries.is_empty() && self.is_word("for") {
                    return Err(struct_walk_error(gspan, &written, Some(&st.right)));
                }
                st.doc = doc;
                entries.push(Entry::statement(st));
            }
            if !self.eat_comma() && !self.at_end() {
                let instead = if self.at(";") {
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
        // a `,` after a part, before another (`for a in xs, b in ys`): walks inside one another
        // repeat `for` (OPEN_QUESTIONS 145); refused once what follows is read as a part, so
        // a condition there is told as one
        let mut comma: Option<Span> = None;
        loop {
            if self.at_end() {
                if clauses.is_empty() {
                    return err(self.span(), "expected `pattern in list` after `for`");
                }
                break;
            }
            let comma_before = comma.take();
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
                    if let Some(at) = comma_before {
                        return Err(Self::comma_walk_error(at));
                    }
                    if self.eat_word("for") {
                        continue;
                    }
                    comma = self.part_end()?;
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
                // (`[k, v] in s` walks a struct as its `[name, value]` pairs, as any walk of a
                // struct does: OPEN_QUESTIONS 145)
                clauses.push(Clause {
                    pattern: to_pattern(e),
                    list,
                    span,
                    fields: false,
                    member: None,
                });
                if let Some(at) = comma_before {
                    return Err(Self::comma_walk_error(at));
                }
                // a walk inside a walk repeats `for`
                if self.eat_word("for") {
                    continue;
                }
                comma = self.part_end()?;
                continue;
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

    /// After a part of a `for`: the end of the brackets, or a `,` (the place of one before
    /// more, which the caller refuses once it reads what follows as a part).
    fn part_end(&mut self) -> R<Option<Span>> {
        if self.at_end() {
            return Ok(None);
        }
        if self.at(",") {
            let at = self.span();
            self.pos += 1;
            return Ok((!self.at_end()).then_some(at));
        }
        err(
            self.span(),
            format!("expected `for` or the end of the walk, found {}", self.describe()),
        )
    }

    fn comma_walk_error(at: Span) -> Error {
        Error::new("E-SYNTAX", at, "a walk inside a walk repeats `for`; a `,` does not join them")
            .with_help("write `for` in place of the `,`: `[m for part in parts for m in part]`")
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
            if !sp.eat("=>") {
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
                Entry::Statement(st) if matches!(st.left, Left::Pattern(Pattern {
                        kind: PatternKind::Name(_),
                        ..
                    }))
            )
        }),
        _ => false,
    }
}

/// The parts written in brackets as a list: members, then perhaps `..rest` at the end
/// (`ExprKind::List`), or with a `..` before the end (`ExprKind::Concat`).
pub(crate) fn list_of_parts(parts: Vec<Part<Expr>>, span: Span) -> Expr {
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
/// members of each part in turn, `[m for part in [[a], xs, [b], ys] for m in part]` (section 4).
/// The names it makes cannot be written in a program, so they hide nothing.
fn spread(parts: Vec<Expr>, span: Span) -> Expr {
    let name = |n: &str| Name {
        name: crate::book::Sym::from(n.to_string()),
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
                    Entry::Statement(st) => match std::rc::Rc::try_unwrap(st).unwrap_or_else(|st| (*st).clone()) {
                    Statement {
                        left:
                            Left::Pattern(Pattern {
                                kind: PatternKind::Name(field),
                                ..
                            }),
                        right,
                        span,
                        ..
                    } => FieldPattern {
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
                    },
                    _ => unreachable!("checked by takes_apart"),
                })
                .collect(),
        },
        _ => unreachable!("checked by takes_apart"),
    };
    Pattern { kind, span }
}

/// Whether `base` of `base[key]: value` is what a rule is written after: a name, or a path
/// of fields from one (`a.b[k]: …`) or from a pattern (`(f: Failure).or[d: _]: …`,
/// OPEN_QUESTIONS 149).
fn rule_owner(base: &Expr) -> bool {
    match &base.kind {
        ExprKind::Name(_) | ExprKind::Id { .. } => true,
        ExprKind::Field { base, .. } => rule_owner(base) || path_pattern(base),
        _ => false,
    }
}

/// Whether `e`, at the start of a path on a statement's left, is a pattern: `s: {}` of
/// `(s: {}).self: s;` (OPEN_QUESTIONS 149). Its names stand for each value of its set, as a
/// rule key's do.
pub(crate) fn path_pattern(e: &Expr) -> bool {
    matches!(e.kind, ExprKind::Binary { op: BinOp::Both, .. })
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
        name: crate::book::Sym::from("id".to_string()),
        span,
    }
}

/// The left of a statement: a pattern when it has that shape, otherwise a condition. The
/// word `id` there is the field `id` (`{ id: Id }`), as any word after `.` is a field, and a
/// text is the name it spells (`"data-row": "4"`).
fn left_of(e: Expr) -> Left {
    if let ExprKind::Id { .. } = e.kind {
        return Left::Pattern(Pattern {
            kind: PatternKind::Name(id_field(e.span)),
            span: e.span,
        });
    }
    // a quoted name, `"data-row": "4"`: the name with that text (`"title"` is `title`)
    if let ExprKind::Text(t) = e.kind {
        return Left::Pattern(Pattern {
            kind: PatternKind::Name(Name { name: crate::book::Sym::from(t), span: e.span }),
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
            name: crate::book::Sym::from(r.to_string()),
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
`[v for [\"body\", v] in s]`, `[e for e: { done: false } in items]`; a later pattern \
may read an earlier walked name: `for a in xs for b: > a in ys`; any other test is a pattern \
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
        ExprKind::Binary { op, left, right, .. } if !matches!(op, BinOp::Both | BinOp::Either | BinOp::And | BinOp::Or) => {
            Some(format!("{} {} {}", without_subject(left, x)?, op.text(), plain(right)))
        }
        _ => None,
    }
}

/// An expression as text, without the parentheses `Display` puts around every group.
/// The comparison written `text`.
pub(crate) fn compare_of(text: &str) -> Compare {
    [Compare::Eq, Compare::Ne, Compare::Lt, Compare::Le, Compare::Gt, Compare::Ge]
        .into_iter()
        .find(|c| c.text() == text)
        .unwrap_or_else(|| panic!("`{text}` is no comparison"))
}

/// The node of the binary operator written `text` (other than `..`, `..=` and `is`).
pub(crate) fn binop_of(text: &str) -> BinOp {
    match text {
        ":" => BinOp::Both,
        "|" => BinOp::Either,
        "or" => BinOp::Or,
        "and" => BinOp::And,
        "+" => BinOp::Add,
        "-" => BinOp::Sub,
        "*" => BinOp::Mul,
        "/" => BinOp::Div,
        "%" => BinOp::Rem,
        c => BinOp::Compare(compare_of(c)),
    }
}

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
