//! A REPL (book section 13, "A REPL"): the compiler used a line at a time.
//!
//! - A line that is a statement (`age: Adult;`) is added to the program. A statement about a
//!   name already given narrows it, as anywhere else. If the program no longer builds, the
//!   statement is not added and the error is the answer.
//! - A line that is an expression (`age + 1`) is a question: the answer is what is left of it
//!   (section 13), the value itself when it is known, written in the language. When it is not
//!   known, the answer is the expression and what is known of each name it waits for:
//!   `age + 1, where age: Int & >= 18`. A name of the program that is a set is shown as what
//!   it is (`Int & >= 18`), a struct with fields still to give as what is left of it.
//! - Taking a statement back, which a program never does: `:undo` takes back the last
//!   statement typed; `:drop name` takes back every statement typed about `name`.
//! - `:left name` writes what is left of a name as source; `:steps name` its steps, each with
//!   the line of the statement it came from; `:rust` the Rust `graph!` would write for the
//!   program so far.
//! - Rust is the edge: a name given with `extern` (a Rust function, or a Rust type) has no
//!   Rust loaded here, so an answer that needs it is shown as waiting for it.

use graph_compiler::book::externs::compile_book_with_externs_in as compile_book;
pub use graph_compiler::book::include::Files;
use graph_compiler::book::{BookError, BookProgram};
use graph_syntax::book as ast;

#[derive(Clone)]
pub struct Repl {
    /// Files loaded at the start (not taken back by `:undo`).
    base: String,
    /// The statements typed, in order.
    typed: Vec<String>,
    /// Whether `include` may read files: only when the person at the terminal named files to
    /// load; never for lines typed in (and never for the web REPL).
    files: Files,
}

const ANSWER: &str = "__answer";

/// The line without a `//` comment (outside quotes).
fn strip_comment(s: &str) -> &str {
    let mut in_str = false;
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => in_str = !in_str,
            b'\\' if in_str => i += 1,
            b'/' if !in_str && i + 1 < b.len() && b[i + 1] == b'/' => return &s[..i],
            _ => {}
        }
        i += 1;
    }
    s
}

fn error_text(e: &BookError) -> String {
    format!("error {}: {}", e.code, e.message)
}

impl Default for Repl {
    fn default() -> Self {
        Self::new()
    }
}

impl Repl {
    /// The whole program: the files loaded, then the statements typed.
    pub fn program_text(&self) -> String {
        self.program(None)
    }

    /// The statements typed, in order.
    pub fn typed(&self) -> &[String] {
        &self.typed
    }

    /// The files loaded first (the units library, say), replaced; the statements typed stay.
    pub fn set_base(&mut self, src: &str) -> Result<(), String> {
        let old = std::mem::replace(&mut self.base, src.to_string());
        if let Err(e) = self.build(None) {
            self.base = old;
            return Err(error_text(&e));
        }
        Ok(())
    }

    /// The Rust `graph!` would write for the program (`:rust`), laid out by prettyplease.
    pub fn rust(&self) -> String {
        rust_of_in(&self.program(None), self.files)
    }

    /// A REPL with nothing loaded; `include` reads no files.
    pub fn new() -> Repl {
        Repl {
            base: String::new(),
            typed: vec![],
            files: Files::Refused,
        }
    }

    /// A REPL with these programs loaded first (the text of files); `include` reads no files.
    pub fn with_source(src: &str) -> Result<Repl, String> {
        Repl::with_source_in(src, Files::Refused)
    }

    /// A REPL with these programs loaded first, `include` reading files or refused.
    pub fn with_source_in(src: &str, files: Files) -> Result<Repl, String> {
        let r = Repl {
            base: src.to_string(),
            typed: vec![],
            files,
        };
        r.build(None).map_err(|e| error_text(&e))?;
        Ok(r)
    }

    /// A REPL with these files loaded first and these statements typed, not built yet;
    /// `include` reads no files (the web REPL's compiles, each in a process of its own).
    pub fn from_parts(base: &str, typed: Vec<String>) -> Repl {
        Repl {
            base: base.to_string(),
            typed,
            files: Files::Refused,
        }
    }

    /// The files loaded first.
    pub fn base(&self) -> &str {
        &self.base
    }

    fn program(&self, extra: Option<&str>) -> String {
        let mut s = self.base.clone();
        for t in &self.typed {
            s.push('\n');
            s.push_str(t);
        }
        if let Some(x) = extra {
            s.push('\n');
            s.push_str(x);
        }
        s
    }

    fn build(&self, extra: Option<&str>) -> Result<BookProgram, BookError> {
        compile_book(&self.program(extra), self.files)
    }

    /// The statements of the program (base and typed), parsed.
    fn statements(&self) -> Vec<ast::Item> {
        ast::parse_program_str(&self.program(None))
            .map(|p| p.items)
            .unwrap_or_default()
    }

    /// Answers one line.
    pub fn line(&mut self, input: &str) -> String {
        let line = strip_comment(input).trim();
        if line.is_empty() {
            return String::new();
        }
        if let Some(cmd) = line.strip_prefix(':') {
            return self.command(cmd.trim());
        }
        let stmt = if line.ends_with(';') {
            line.to_string()
        } else {
            format!("{line};")
        };
        if let Ok(p) = ast::parse_program_str(&stmt) {
            if !p.items.is_empty() {
                self.typed.push(stmt);
                return match self.build(None) {
                    Ok(_) => String::new(),
                    Err(e) => {
                        self.typed.pop();
                        error_text(&e)
                    }
                };
            }
        }
        self.question(line.trim_end_matches(';'))
    }

    fn command(&mut self, cmd: &str) -> String {
        let (word, rest) = cmd
            .split_once(' ')
            .map(|(a, b)| (a, b.trim()))
            .unwrap_or((cmd, ""));
        match word {
            "undo" => match self.typed.pop() {
                Some(s) => format!("took back `{s}`"),
                None => "nothing to take back".into(),
            },
            "drop" => {
                let before = self.typed.len();
                self.typed.retain(|s| {
                    !ast::parse_program_str(s).is_ok_and(|p| {
                        p.items.iter().any(|i| match i {
                            ast::Item::Statement(st) => {
                                st.left.as_name().is_some_and(|n| n.name == rest)
                            }
                            ast::Item::Tag(t) => t.name.name == rest,
                            _ => false,
                        })
                    })
                });
                format!(
                    "took back {} statement(s) about `{rest}`",
                    before - self.typed.len()
                )
            }
            "left" => match self.build(None).and_then(|p| p.what_is_left(rest)) {
                Ok(s) => s.trim_end().to_string(),
                Err(e) => error_text(&e),
            },
            "rust" => self.rust(),
            "steps" => match self.build(None).and_then(|p| p.steps(rest)) {
                Ok(steps) => steps
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let reads: Vec<String> = s.reads.iter().map(|r| r.to_string()).collect();
                        format!(
                            "{i}: {} {} [{}] line {}: {}",
                            s.op,
                            s.text,
                            reads.join(", "),
                            s.line,
                            s.statement
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
                Err(e) => error_text(&e),
            },
            other => format!(
                "unknown command `:{other}` (try :undo, :drop name, :left name, :steps name, :rust)"
            ),
        }
    }

    /// The right-hand sides of the statements about a name, as written.
    fn definition(&self, name: &str) -> Option<String> {
        let src = self.program(None);
        let mut parts = Vec::new();
        for it in self.statements() {
            if let ast::Item::Statement(st) = it {
                if st.left.as_name().is_some_and(|n| n.name == name) {
                    parts.push(text_of(&src, st.right.span)?);
                }
            }
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" & "))
        }
    }

    /// What is known of a name not known: a set as what it is (following names that only name
    /// another set), or a Rust item waiting for its Rust.
    fn known_of(&self, name: &str, depth: u32) -> String {
        for it in self.statements() {
            match it {
                ast::Item::ExternRustFn(e) if e.name.name == name => {
                    let p = e
                        .path
                        .as_ref()
                        .map(|p| p.text.replace(" :: ", "::"))
                        .unwrap_or_else(|| name.to_string());
                    return format!("a Rust function ({p}), waiting for its Rust");
                }
                ast::Item::ExternType(e) if e.name.name == name => {
                    let p = e
                        .path
                        .as_ref()
                        .map(|p| p.text.replace(" :: ", "::"))
                        .unwrap_or_else(|| name.to_string());
                    return format!("kept by a Rust type ({p}), waiting for its Rust");
                }
                _ => {}
            }
        }
        // the program's own statements about it: a narrowing of one other name is that name's set
        let defs: Vec<String> = {
            let src = self.program(None);
            self.statements()
                .into_iter()
                .filter_map(|it| match it {
                    ast::Item::Statement(st)
                        if st.left.as_name().is_some_and(|n| n.name == name) =>
                    {
                        text_of(&src, st.right.span)
                    }
                    _ => None,
                })
                .collect()
        };
        let parts: Vec<String> = defs
            .iter()
            .map(|d| {
                let d = d.trim();
                let is_name = !d.is_empty() && d.chars().all(|c| c.is_alphanumeric() || c == '_');
                match (is_name && depth < 8, self.definition(d)) {
                    (true, Some(_)) => self.known_of(d, depth + 1),
                    _ => d.to_string(),
                }
            })
            .collect();
        if parts.is_empty() {
            "_".into()
        } else {
            parts.join(" & ")
        }
    }

    fn question(&mut self, expr: &str) -> String {
        let parsed = match ast::parse_expr_str(expr) {
            Ok(e) => e,
            Err(e) => return format!("error {}: {}", e.code, e.msg),
        };
        let p = match self.build(Some(&format!("{ANSWER}: {expr};"))) {
            Ok(p) => p,
            Err(e) => return error_text(&e),
        };
        let rust = self.waits_for_rust(&parsed);
        match p.show(ANSWER) {
            Ok(v) if !rust => return v,
            // a set may be empty (section 3): asked for, it is shown as what it is. Only where
            // its value is needed (`(lo & < 4) + 1`) is it an error, and then the program does
            // not build
            Err(e) if e.code == "E-NEVER" && p.type_of(ANSWER).is_ok_and(|t| t == "never") => {
                return "never".into()
            }
            // a struct with an empty field is itself empty (OPEN_QUESTIONS 2, as decided)
            Err(e) if e.code == "E-NEVER" && e.message.starts_with("field `") => {
                return "never".into()
            }
            Ok(_) => {}
            Err(e) if e.code != "E-NOT-KNOWN" => {
                // a name that waits for Rust is shown as waiting, not as an error
                if !rust {
                    return error_text(&e);
                }
            }
            Err(_) => {}
        }
        // a name alone: a struct with fields still to give is what is left of it; any other
        // name not known is a set, shown as what it is (`Adult` -> `Int & >= 18`)
        if let ast::ExprKind::Name(n) = &parsed.kind {
            if self.is_struct_with_fields_to_give(&p, &n.name) {
                return match p.what_is_left(&n.name) {
                    Ok(s) => s.trim_end().to_string(),
                    Err(e) => error_text(&e),
                };
            }
            if self.definition(&n.name).is_some() || self.known_of(&n.name, 0) != "_" {
                return self.known_of(&n.name, 0);
            }
        }
        // what it waits for
        let mut names = Vec::new();
        names_in(&parsed, &mut names);
        let mut wheres = Vec::new();
        for n in names {
            if wheres
                .iter()
                .any(|w: &String| w.starts_with(&format!("{n}:")))
            {
                continue;
            }
            let rust = self.known_of(&n, 0);
            if rust.contains("waiting for its Rust")
                || (self.definition(&n).is_some()
                    && p.show(&n).is_err()
                    && !self.is_struct_with_fields_to_give(&p, &n))
            {
                wheres.push(format!("{n}: {rust}"));
            }
        }
        if wheres.is_empty() {
            expr.to_string()
        } else {
            format!("{expr}, where {}", wheres.join(", "))
        }
    }

    fn is_struct_with_fields_to_give(&self, p: &BookProgram, name: &str) -> bool {
        p.type_of(name)
            .is_ok_and(|t| t.trim_start().starts_with('{'))
            && p.show(name).is_err()
    }

    fn waits_for_rust(&self, e: &ast::Expr) -> bool {
        let mut names = Vec::new();
        names_in(e, &mut names);
        names
            .iter()
            .any(|n| self.known_of(n, 0).contains("waiting for its Rust"))
    }
}

fn text_of(src: &str, sp: proc_macro2::Span) -> Option<String> {
    let (s, e) = (sp.start(), sp.end());
    let lines: Vec<&str> = src.lines().collect();
    let mut out = String::new();
    for l in s.line..=e.line {
        let chars: Vec<char> = lines.get(l.checked_sub(1)?)?.chars().collect();
        let a = if l == s.line { s.column } else { 0 };
        let b = if l == e.line {
            e.column.min(chars.len())
        } else {
            chars.len()
        };
        if a <= b {
            out.extend(&chars[a..b]);
        }
        if l != e.line {
            out.push(' ');
        }
    }
    Some(out)
}

/// The names an expression mentions, in order.
fn names_in(e: &ast::Expr, out: &mut Vec<String>) {
    use ast::ExprKind as K;
    match &e.kind {
        K::Name(n) => {
            if !out.contains(&n.name) {
                out.push(n.name.clone())
            }
        }
        K::Field { base, .. } => names_in(base, out),
        K::Index { base, index } => {
            names_in(base, out);
            names_in(index, out);
        }
        K::Neg(x) | K::Not(x) | K::In(x) => names_in(x, out),
        K::Bound { value, .. } => names_in(value, out),
        K::Binary { left, right, .. } => {
            names_in(left, out);
            names_in(right, out);
        }
        K::List { items, rest } => {
            for x in items {
                names_in(x, out);
            }
            if let Some(r) = rest {
                names_in(r, out);
            }
        }
        K::Struct { entries } => {
            for en in entries {
                match en {
                    ast::Entry::Statement(st) => names_in(&st.right, out),
                    ast::Entry::Copy { from, .. } => names_in(from, out),
                }
            }
        }
        K::Match { subject, arms } => {
            names_in(subject, out);
            for a in arms {
                names_in(&a.result, out);
            }
        }
        _ => {}
    }
}

/// The Rust `graph!` would write for a program, laid out (or as tokens, if it does not parse
/// as Rust).
/// `include` reads no files here: the program is one typed in.
pub fn rust_of(src: &str) -> String {
    rust_of_in(src, Files::Refused)
}

/// `rust_of`, with `include` reading files or refused.
pub fn rust_of_in(src: &str, files: Files) -> String {
    let ts: proc_macro2::TokenStream = match src.parse() {
        Ok(t) => t,
        Err(e) => return format!("error: the program is not Rust tokens: {e}"),
    };
    let out = graph_codegen::book_expand_in(ts, None, files);
    match syn::parse2::<syn::File>(out.clone()) {
        Ok(f) => prettyplease::unparse(&f),
        Err(_) => out.to_string(),
    }
}
