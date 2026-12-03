//! A REPL (book section 13, "A REPL"): the compiler used a line at a time.
//!
//! - A line that is a statement (`age: Adult;`) is added to the program. A statement about a
//!   name already given narrows it, as anywhere else. If the program no longer builds, the
//!   statement is not added and the error is the answer.
//! - A line that is an expression (`age + 1`) is a question: the answer is what is left of it
//!   (section 13), the value itself when it is known, written in the language by the
//!   library's view (section 10): its data fields, breadth first within about 160
//!   characters; `:full name` writes it with no bounds. When it is not
//!   known, the answer is the expression and what is known of each name it waits for:
//!   `age + 1, where age: Int: >= 18`. A name of the program that is a set is shown as what
//!   it is (`Int: >= 18`), a struct with fields still to give as what is left of it.
//! - Taking a statement back, which a program never does: `:undo` takes back the last
//!   statement typed; `:drop name` takes back every statement typed about `name`.
//! - `:left name` writes what is left of a name as source; `:steps name` its steps, each with
//!   the line of the statement it came from; `:rust` the Rust `graph!` would write for the
//!   program so far.
//! - `:defs` lists the names defined (typed here, then those of each file loaded), each with
//!   what it is on one line; `:defs prefix` only the names starting with `prefix`;
//!   `:defs library` the library's. `:help` lists the commands.
//! - Rust is the edge: a name given with `extern` (a Rust function, or a Rust type) has no
//!   Rust loaded here, so an answer that needs it is shown as waiting for it.

pub use graph_compiler::book::include::Files;
use graph_compiler::book::{BookProgram, Error};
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
    /// The files loaded, each by its name and the line of the program it starts at (for
    /// `:defs`). Empty when the files are not named.
    loaded: Vec<(String, usize)>,
    /// The directory `include`s are relative to (the first file's, at the terminal).
    dir: Option<std::path::PathBuf>,
}

/// One name `:defs` lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Def {
    /// Where it comes from: `typed` (this session), the name of a file loaded, or a part of
    /// the library (`lists`, `structs`, `tags`, `fields of a number`, ...).
    pub group: String,
    pub name: String,
    /// What it is, on one line: its value when known, else its set, as the REPL answers it
    /// (for the library: its statement, or what it is for).
    pub answer: String,
    /// Whether it is a struct Rust would run (section 12).
    pub runs: bool,
}

/// What `:help` says.
pub const HELP: &str = "\
:defs              the names defined: those typed here, then those of each file loaded
:defs prefix       only the names that start with prefix
:defs library      the library: List, its structs, its tags, and the fields values have
:undo              take back the last statement typed
:drop name         take back every statement typed about name
:left name         what is left of name, written as source
:steps name        the steps left for name, each with the line of its statement
:rust              the Rust `graph!` would write for the program so far
:full name         the value of name (or of an expression) written whole, with no bounds
:type expression   the inferred set of possible values, without evaluating its inputs
:assert-type expression = set
                   check that its inferred set is exactly the expected set
:help              this list";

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

/// The `// silence: W-…` comment that ends a line (`rest` is the line after its code), kept
/// with the statement it ends: the one comment that means something to the compiler.
fn silence_comment(rest: &str) -> Option<&str> {
    let c = rest.trim();
    c.strip_prefix("//")?.trim_start().starts_with("silence:").then_some(c)
}

fn error_text(e: &Error) -> String {
    format!("error {}: {}", e.code, e.text())
}

/// A warning as the REPL tells it, under the line it is about.
pub fn warning_text(w: &Error) -> String {
    format!("warning {}: {}", w.code, w.text())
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

    /// Whether the program (files loaded and statements typed) builds: its error, if not.
    pub fn check(&self) -> Result<(), String> {
        self.build(None).map(|_| ()).map_err(|e| error_text(&e))
    }

    /// The statements typed, in order.
    pub fn typed(&self) -> &[String] {
        &self.typed
    }

    /// The files loaded first (the units library, say), replaced; the statements typed stay.
    pub fn set_base(&mut self, src: &str) -> Result<(), String> {
        let old = std::mem::replace(&mut self.base, src.to_string());
        self.loaded.clear();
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
            loaded: vec![],
            dir: None,
        }
    }

    /// A REPL with these programs loaded first (the text of files); `include` reads no files.
    pub fn with_source(src: &str) -> Result<Repl, String> {
        Repl::with_source_in(src, Files::Refused)
    }

    /// A REPL with these programs loaded first, `include` reading files or refused.
    pub fn with_source_in(src: &str, files: Files) -> Result<Repl, String> {
        Repl::with_source_at(src, files, None)
    }

    /// `with_source_in`, its `include`s relative to `dir` (with none, to the crate being
    /// built or the working directory).
    pub fn with_source_at(
        src: &str,
        files: Files,
        dir: Option<std::path::PathBuf>,
    ) -> Result<Repl, String> {
        let r = Repl {
            base: src.to_string(),
            typed: vec![],
            files,
            loaded: vec![],
            dir,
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
            loaded: vec![],
            dir: None,
        }
    }

    /// A REPL with these files (name and text) loaded first, `include` reading files or
    /// refused; `:defs` lists their names under each file.
    pub fn with_files_in(files: &[(String, String)], include: Files) -> Result<Repl, String> {
        Repl::with_files_at(files, include, None)
    }

    /// `with_files_in`, their `include`s relative to `dir` (the first file's directory, at
    /// the terminal).
    pub fn with_files_at(
        files: &[(String, String)],
        include: Files,
        dir: Option<std::path::PathBuf>,
    ) -> Result<Repl, String> {
        let mut src = String::new();
        let mut loaded = Vec::new();
        for (name, text) in files {
            loaded.push((name.clone(), src.matches('\n').count() + 1));
            src.push_str(text);
            src.push('\n');
        }
        let mut r = Repl::with_source_at(&src, include, dir)?;
        r.loaded = loaded;
        Ok(r)
    }

    /// The same REPL, its `include`s read from `files`.
    pub fn with_files(mut self, files: Files) -> Repl {
        self.files = files;
        self
    }

    /// Names the files loaded first as one file (`:defs` lists their names under it).
    pub fn name_loaded(&mut self, name: &str) {
        self.loaded = vec![(name.to_string(), 1)];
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

    fn build(&self, extra: Option<&str>) -> Result<BookProgram, Error> {
        graph_compiler::Source::text(&self.program(extra))
            .relative_to(self.dir.clone())
            .files(self.files)
            .evaluate()
    }

    /// `build`, with each field nobody narrows read as one value given later, as what is left
    /// for Rust reads it (`Source::over_inputs`, OPEN_QUESTIONS 95): for `:type`, the set of
    /// every value an expression may be once its inputs are given.
    fn build_over_inputs(&self, extra: Option<&str>) -> Result<BookProgram, Error> {
        graph_compiler::Source::text(&self.program(extra))
            .relative_to(self.dir.clone())
            .files(self.files)
            .over_inputs()
            .evaluate()
    }

    /// The statements of the program (base and typed), parsed.
    fn statements(&self) -> Vec<ast::Item> {
        ast::parse_program_str(&self.program(None))
            .map(|p| p.items)
            .unwrap_or_default()
    }

    /// The first and last line of each statement typed, in `program_text`.
    pub fn typed_lines(&self) -> Vec<(usize, usize)> {
        let mut line = 1 + self.base.matches('\n').count();
        self.typed
            .iter()
            .map(|t| {
                let first = line + 1;
                line = first + t.matches('\n').count();
                (first, line)
            })
            .collect()
    }

    /// The warnings of `p` (the program as typed, perhaps with more after it) whose place is
    /// on the lines `first..=last` of its text, as the REPL tells them.
    pub fn warnings_on(p: &BookProgram, first: usize, last: usize) -> Vec<String> {
        p.own_warnings()
            .iter()
            .filter(|w| (first..=last).contains(&w.line()))
            .map(warning_text)
            .collect()
    }

    /// Answers one line.
    pub fn line(&mut self, input: &str) -> String {
        let code = strip_comment(input);
        let line = code.trim();
        if line.is_empty() {
            return String::new();
        }
        if let Some(cmd) = line.strip_prefix(':') {
            return self.command(cmd.trim());
        }
        let silence = silence_comment(&input[code.len()..]);
        let stmt = if line.ends_with(';') {
            line.to_string()
        } else {
            format!("{line};")
        };
        match ast::parse_program_str(&stmt) {
            Ok(p) if !p.items.is_empty() => {
                self.typed.push(match silence {
                    Some(c) => format!("{stmt}  {c}"),
                    None => stmt,
                });
                return match self.build(None) {
                    // the warnings of the line typed, each on a line of its own
                    Ok(p) => {
                        let (first, last) = *self.typed_lines().last().unwrap();
                        Self::warnings_on(&p, first, last).join("\n")
                    }
                    Err(e) => {
                        self.typed.pop();
                        error_text(&e)
                    }
                };
            }
            // a line that reads as neither a statement nor a question: the error that got
            // further into the line is the one about what was meant (`x: if a then b` is a
            // statement that goes wrong at `if`, not a question that goes wrong at `:`)
            Err(as_statement) => {
                let question = line.trim_end_matches(';');
                if let Err(as_question) = ast::parse_expr_str(question) {
                    let at = |e: &graph_syntax::Error| (e.line(), e.column());
                    if at(&as_statement) >= at(&as_question) {
                        return format!("error {}: {}", as_statement.code, as_statement.text());
                    }
                }
            }
            Ok(_) => {}
        }
        self.question(line.trim_end_matches(';'), silence)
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
            "type" => {
                if rest.is_empty() {
                    return "`:type` shows an inferred set: `:type expression`".into();
                }
                let expr = rest.trim_end_matches(';');
                let stmt = format!("{ANSWER}: {expr};");
                match self.build_over_inputs(Some(&stmt)).and_then(|p| p.type_of(ANSWER)) {
                    Ok(s) => s,
                    Err(e) => error_text(&e),
                }
            }
            "assert-type" => {
                let Some((expr, expected)) = rest.split_once(" = ") else {
                    return "error E-TYPE-ASSERT: use `:assert-type expression = expected_set`".into();
                };
                let expected = expected.trim().trim_end_matches(';');
                let stmt = format!("{ANSWER}: {};\n__expected_type: {expected};", expr.trim());
                match self.build_over_inputs(Some(&stmt)) {
                    Ok(p) => match p.same_type(ANSWER, "__expected_type") {
                        Ok(true) => format!("ok: inferred type is {}", p.type_of(ANSWER).unwrap_or_default()),
                        Ok(false) => format!(
                            "error E-TYPE-ASSERT: inferred type does not match the expected set\n  inferred: {}\n  expected: {}",
                            p.type_of(ANSWER).unwrap_or_default(),
                            p.type_of("__expected_type").unwrap_or_default(),
                        ),
                        Err(e) => error_text(&e),
                    },
                    Err(e) => error_text(&e),
                }
            }
            "full" => {
                if rest.is_empty() {
                    return "`:full` writes a value: `:full name`".into();
                }
                let expr = rest.trim_end_matches(';');
                let stmt = format!("{ANSWER}: {expr};");
                match self.build(Some(&stmt)).and_then(|p| p.view_full(ANSWER)) {
                    Ok(s) => s,
                    Err(e) => error_text(&e),
                }
            }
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
            "defs" => defs_text(&self.defs(rest), rest),
            "help" => HELP.into(),
            other => format!("unknown command `:{other}` (:help lists them)"),
        }
    }

    /// The right-hand sides of the statements about a name, as written.
    fn definition(&self, name: &str) -> Option<String> {
        Self::definition_in(&self.statements(), &self.program(None), name)
    }

    /// `definition`, from the program's statements already read.
    fn definition_in(items: &[ast::Item], src: &str, name: &str) -> Option<String> {
        let mut parts = Vec::new();
        for it in items {
            if let ast::Item::Statement(st) = it {
                if st.left.as_name().is_some_and(|n| n.name == name) {
                    parts.push(text_of(src, st.right.span)?);
                }
            }
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(": "))
        }
    }

    /// What is known of a name not known: a set as what it is (following names that only name
    /// another set), or a Rust item waiting for its Rust.
    fn known_of(&self, name: &str, depth: u32) -> String {
        Self::known_of_in(&self.statements(), &self.program(None), name, depth)
    }

    /// `known_of`, from the program's statements already read.
    fn known_of_in(items: &[ast::Item], src: &str, name: &str, depth: u32) -> String {
        for it in items {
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
        // `name.build.rust: "…";`: the Rust type that keeps its values
        let program = ast::Program { items: items.to_vec(), doc: None, silences: Vec::new(), parts: Vec::new() };
        if let Some((_, p)) = graph_compiler::book::settings::rust_in_text(&program).into_iter().find(|(n, _)| n == name) {
            return format!("kept by a Rust type ({p}), waiting for its Rust");
        }
        // the program's own statements about it: a narrowing of one other name is that name's set
        let defs: Vec<String> = items
            .iter()
            .filter_map(|it| match it {
                ast::Item::Statement(st) if st.left.as_name().is_some_and(|n| n.name == name) => {
                    text_of(src, st.right.span)
                }
                _ => None,
            })
            .collect();
        let parts: Vec<String> = defs
            .iter()
            .map(|d| {
                let d = d.trim();
                let is_name = !d.is_empty() && d.chars().all(|c| c.is_alphanumeric() || c == '_');
                match (is_name && depth < 8, Self::definition_in(items, src, d)) {
                    (true, Some(_)) => Self::known_of_in(items, src, d, depth + 1),
                    _ => d.to_string(),
                }
            })
            .collect();
        if parts.is_empty() {
            "_".into()
        } else {
            parts.join(": ")
        }
    }

    fn question(&mut self, expr: &str, silence: Option<&str>) -> String {
        let parsed = match ast::parse_expr_str(expr) {
            Ok(e) => e,
            Err(e) => return format!("error {}: {}", e.code, e.text()),
        };
        let asked = format!("{ANSWER}: {expr};  {}", silence.unwrap_or(""));
        let p = match self.build(Some(&asked)) {
            Ok(p) => p,
            // a set may be empty (section 3): asked for, it is shown as what it is. Only a
            // name, a field or what an operator works on may not be, and then the program
            // does not build
            Err(e)
                if e.code == "E-NEVER"
                    && (e.message.starts_with(&format!("`{ANSWER}` "))
                        || e.message.starts_with(&format!("`{ANSWER}."))) =>
            {
                return "never".into()
            }
            Err(e) => return error_text(&e),
        };
        // the question is the line after the program: its warnings come after the answer
        let line = self.program(None).matches('\n').count() + 2;
        let mut out = self.answer_with(&p, ANSWER, expr, &parsed);
        for w in Self::warnings_on(&p, line, line) {
            out.push('\n');
            out.push_str(&w);
        }
        out
    }

    /// The answer to the question `expr`, already asked in the program `p` as the name
    /// `name` (`name: expr;`): what `line` answers, without compiling the program again (a
    /// notebook asks all its cells' questions in one program).
    pub fn answer_in(&self, p: &BookProgram, name: &str, expr: &str) -> String {
        match ast::parse_expr_str(expr) {
            Ok(parsed) => self.answer_with(p, name, expr, &parsed),
            Err(e) => format!("error {}: {}", e.code, e.text()),
        }
    }

    fn answer_with(&self, p: &BookProgram, answer: &str, expr: &str, parsed: &ast::Expr) -> String {
        let rust = self.waits_for_rust(parsed);
        match p.view(answer) {
            Ok(v) if !rust => return v,
            // a set may be empty (section 3): asked for, it is shown as what it is. Only where
            // its value is needed (`(lo: < 4) + 1`) is it an error, and then the program does
            // not build
            Err(e) if e.code == "E-NEVER" && p.type_of(answer).is_ok_and(|t| t == "never") => {
                return "never".into()
            }
            // a struct with an empty field is itself empty (OPEN_QUESTIONS 2, as decided)
            Err(e) if e.code == "E-NEVER" && e.message.starts_with("field `") => {
                return "never".into()
            }
            Ok(_) => {}
            Err(e) if e.code != "E-MANY-VALUES" => {
                // a name that waits for Rust is shown as waiting, not as an error
                if !rust {
                    return error_text(&e);
                }
            }
            Err(_) => {}
        }
        // a name alone: a struct with fields still to give is what is left of it; any other
        // name not known is a set, shown as what it is (`Adult` -> `Int: >= 18`)
        if let ast::ExprKind::Name(n) = &parsed.kind {
            if let Some((left, _)) = struct_left(p, &n.name) {
                return left;
            }
            if self.definition(&n.name).is_some() || self.known_of(&n.name, 0) != "_" {
                return self.known_of(&n.name, 0);
            }
        }
        // what it waits for
        let mut names = Vec::new();
        names_in(parsed, &mut names);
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
                    && p.view(&n).is_err()
                    && struct_left(p, &n).is_none())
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

    /// The names `:defs` lists: `library` (and a prefix after it) for the library's, else
    /// the program's, starting with the prefix given.
    pub fn defs(&self, arg: &str) -> Vec<Def> {
        let arg = arg.trim();
        match arg.strip_prefix("library") {
            Some(rest) if rest.is_empty() || rest.starts_with(' ') => {
                let prefix = rest.trim();
                library_defs()
                    .into_iter()
                    .filter(|d| d.name.starts_with(prefix))
                    .collect()
            }
            _ => self.program_defs(arg),
        }
    }

    /// The names the program defines, in source order: those typed first, then those of the
    /// files loaded, by file. The program is read and worked out once for all of them.
    fn program_defs(&self, prefix: &str) -> Vec<Def> {
        let src = self.program(None);
        let items = ast::parse_program_str(&src)
            .map(|p| p.items)
            .unwrap_or_default();
        // the first line of the statements typed (each typed statement follows a new line)
        let typed_from = self.base.matches('\n').count() + 2;
        let group = |line: usize| -> String {
            if line >= typed_from {
                return "typed".into();
            }
            self.loaded
                .iter()
                .rev()
                .find(|(_, from)| *from <= line)
                .map(|(n, _)| n.clone())
                .unwrap_or_else(|| "loaded".into())
        };
        // (name, line, is a tag, the file it is in when included) in source order, each
        // name once: the program's, then the files it includes
        type Found = Vec<(String, usize, bool, Option<String>)>;
        fn walk(items: &[ast::Item], file: Option<&str>, prefix: &str, names: &mut Found) {
            for it in items {
                let (n, tag) = match it {
                    ast::Item::Statement(st) => match st.left.as_name() {
                        Some(n) => (n, st.tag_name().is_some()),
                        None => continue,
                    },
                    ast::Item::ExternRustFn(e) => (&e.name, false),
                    ast::Item::ExternType(e) => (&e.name, false),
                    ast::Item::Scope(sc) => {
                        let f = sc.module.as_ref().map(|m| format!("{m}.graph"));
                        walk(&sc.items, f.as_deref().or(file), prefix, names);
                        continue;
                    }
                    _ => continue,
                };
                if n.name.starts_with(prefix) && !names.iter().any(|x| x.0 == n.name) {
                    names.push((
                        n.name.to_string(),
                        ast::line(n.span),
                        tag,
                        file.map(str::to_string),
                    ));
                }
            }
        }
        let mut names: Found = Vec::new();
        let program = ast::Program {
            items: items.clone(),
            doc: None,
            silences: Vec::new(),
            parts: Vec::new(),
        };
        let expanded =
            graph_compiler::book::include::expand_in(&program, self.dir.as_deref(), self.files)
                .map(|p| p.items)
                .unwrap_or_else(|_| items.clone());
        walk(&expanded, None, prefix, &mut names);
        if names.is_empty() {
            return vec![];
        }
        let p = self.build(None);
        let mut answers = Vec::new();
        let mut structs = false;
        for (name, line, tag, file) in names {
            let (answer, is_struct) = match &p {
                _ if tag => ("an id".to_string(), false),
                Ok(p) => self.short_answer(p, &items, &src, &name),
                Err(e) => (error_text(e), false),
            };
            structs |= is_struct;
            answers.push((name, line, answer, file));
        }
        // the structs Rust runs: only a struct with fields still to give is one, so the
        // program is compiled for Rust only when there is such a struct
        let runs: Vec<String> = if structs {
            graph_compiler::Source::text(&src)
                .relative_to(self.dir.clone())
                .files(self.files)
                .lower()
                .ok()
                .map(|c| c.items.runners.into_iter().map(|r| r.name).collect())
                .unwrap_or_default()
        } else {
            vec![]
        };
        let mut typed = Vec::new();
        let mut loaded = Vec::new();
        for (name, line, answer, file) in answers {
            let typed_here = file.is_none() && line >= typed_from;
            let d = Def {
                group: file.unwrap_or_else(|| group(line)),
                runs: runs.contains(&name),
                answer: one_line(&answer),
                name,
            };
            if typed_here {
                typed.push(d);
            } else {
                loaded.push(d);
            }
        }
        // the files loaded keep their order; `typed` comes first
        typed.extend(loaded);
        typed
    }

    /// What the REPL answers for a name alone, worked out from a program already built, and
    /// whether it is a struct with fields still to give.
    fn short_answer(
        &self,
        p: &BookProgram,
        items: &[ast::Item],
        src: &str,
        name: &str,
    ) -> (String, bool) {
        let known = Self::known_of_in(items, src, name, 0);
        if known.contains("waiting for its Rust") {
            return (known, false);
        }
        match p.view(name) {
            Ok(v) => (v, false),
            Err(e) if e.code == "E-NEVER" => ("never".into(), false),
            Err(e) if e.code == "E-MANY-VALUES" => {
                // a struct with fields still to give is shown as its own statement of what is
                // left; any other set as what it is
                match struct_left(p, name) {
                    Some((_, own)) => (own, true),
                    None => (known, false),
                }
            }
            Err(e) => (error_text(&e), false),
        }
    }

    fn waits_for_rust(&self, e: &ast::Expr) -> bool {
        let mut names = Vec::new();
        names_in(e, &mut names);
        names
            .iter()
            .any(|n| self.known_of(n, 0).contains("waiting for its Rust"))
    }
}

/// What is left of a name that is a struct with fields still to give: all of it (the
/// statements of the names it reads, then its own), and its own statement on one line without
/// `name:` and `;`. `None` for any other name. (What is left is read, rather than the set's
/// text: writing a struct's set out in full is slow.)
fn struct_left(p: &BookProgram, name: &str) -> Option<(String, String)> {
    if p.view(name).is_ok() {
        return None;
    }
    let s = p.what_is_left(name).ok()?;
    let head = format!("{name}:");
    let at = s
        .match_indices(&head)
        .find(|(i, _)| *i == 0 || s[..*i].ends_with('\n'))
        .map_or(0, |(i, _)| i + head.len());
    let own = one_line(s[at..].trim().trim_end_matches(';')).replace(", }", " }");
    own.starts_with('{')
        .then(|| (s.trim_end().to_string(), own))
}

/// A text on one line: its spaces and line breaks made single spaces, cut at 80 characters.
fn one_line(s: &str) -> String {
    cut(s, 80)
}

/// A text on one line, cut at `n` characters.
fn cut(s: &str, n: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= n {
        s
    } else {
        let mut t: String = s.chars().take(n - 1).collect();
        t.push('…');
        t
    }
}

/// What `:defs` shows: the names under their groups, one per line.
fn defs_text(defs: &[Def], arg: &str) -> String {
    if defs.is_empty() {
        return match arg.trim() {
            "" => "nothing is defined yet".into(),
            a => format!("no name starts with `{a}`"),
        };
    }
    let mut out = String::new();
    let mut group = None;
    for d in defs {
        if group != Some(&d.group) {
            out.push_str(&d.group);
            out.push_str(":\n");
            group = Some(&d.group);
        }
        out.push_str(&format!("  {}: {}", d.name, d.answer));
        if d.runs {
            out.push_str("   (Rust runs it)");
        }
        out.push('\n');
    }
    out.pop();
    out
}

/// The fields every value of a kind has (book section 10, "What a value already has"), each
/// with what it is.
const VALUE_FIELDS: &[(&str, &[(&str, &str)])] = &[
    (
        "fields of a number",
        &[
            ("abs", "the number without its sign"),
            ("floor", "the whole number at or below it"),
            ("ceil", "the whole number at or above it"),
            ("round", "the nearest whole number"),
            ("binary", "its finite binary expansion: { significand, exponent }"),
            ("decimal", "its finite decimal expansion: { digits, places }"),
            ("f64", "the nearest F64 (Rust's f64)"),
            ("f32", "the nearest F32 (Rust's f32)"),
            ("add", "operator field: `x + y`"),
            ("sub", "operator field: `x - y`"),
            ("mul", "operator field: `x * y`"),
            ("div", "operator field: `x / y`"),
            ("rem", "operator field: `x % y`"),
            ("neg", "operator field: `-x`"),
            ("eq", "operator field: `x == y`"),
            (
                "cmp",
                "operator field: `Less`, `Same`, `Greater` or `Unordered`",
            ),
            (
                "repr",
                "the number written as in the language (Rust's Debug)",
            ),
            ("display", "the number written for people (Rust's Display)"),
        ],
    ),
    (
        "fields of a list",
        &[
            ("first", "its first member (its own field)"),
            ("rest", "the list after the first member (its own field)"),
            ("len", "how many members it has (its own field)"),
            ("sum", "the members added (a list, not empty)"),
            ("min", "the least member (a list, not empty)"),
            ("max", "the greatest member (a list, not empty)"),
            (
                "sorted",
                "the members in the order their `cmp` gives (a list)",
            ),
            ("reversed", "the members last to first (a list)"),
            (
                "repr",
                "the list written as in the language, when its members have one",
            ),
        ],
    ),
    (
        "fields of a text",
        &[
            ("len", "how many characters it has"),
            ("trim", "the text without spaces at either end"),
            ("upper", "the text in capitals"),
            ("lower", "the text in small letters"),
            ("chars", "its characters, each a text"),
            ("int", "the whole number it spells, or `NotANumber`"),
            ("float", "the number it spells, or `NotANumber`"),
            ("repr", "the text in quotes, as written in the language"),
            ("display", "the text itself"),
        ],
    ),
    (
        "fields of a Bool",
        &[
            ("repr", "`true` or `false`"),
            ("display", "`true` or `false`"),
        ],
    ),
    ("fields of an id", &[("repr", "its name")]),
    (
        "fields of a set made from a list",
        &[
            ("members", "its members, each once, as a list"),
            ("len", "how many members it has"),
        ],
    ),
];

/// The library's names (`prelude.graph`, then the fields every value of a kind has).
fn library_defs() -> Vec<Def> {
    let src = graph_compiler::book::library::LIBRARY_SOURCE;
    let lines: Vec<&str> = src.lines().collect();
    let items = ast::parse_program_str(src)
        .map(|p| p.items)
        .unwrap_or_default();
    // the first sentence of the comment just above a line, if there is one
    let comment_above = |line: usize| -> Option<String> {
        let mut parts = Vec::new();
        let mut l = line.checked_sub(1)?;
        while l >= 1 {
            let t = lines.get(l - 1)?.trim();
            let Some(c) = t.strip_prefix("//") else { break };
            parts.push(c.trim());
            l -= 1;
        }
        parts.reverse();
        let text = parts.join(" ");
        let first = match text.find(". ") {
            Some(i) => &text[..=i],
            None => text.as_str(),
        };
        (!first.is_empty()).then(|| first.to_string())
    };
    let (mut lists, mut structs, mut tags) = (Vec::new(), Vec::new(), Vec::new());
    for it in &items {
        match it {
            ast::Item::Statement(st) if st.tag_name().is_some() => tags.push(Def {
                group: "ids".into(),
                name: st.tag_name().unwrap().name.to_string(),
                answer: "an id: a value unique to where it is written".into(),
                runs: false,
            }),
            ast::Item::Statement(st) => {
                let Some(n) = st.left.as_name() else { continue };
                let stmt = one_line(&text_of(src, st.right.span).unwrap_or_default());
                // a long statement: the names of its fields (for a struct), and what the
                // comment above it says it is for
                let answer = if stmt.chars().count() < 80 {
                    stmt
                } else {
                    let fields = match &st.right.kind {
                        ast::ExprKind::Struct { entries } => {
                            let names: Vec<&str> = entries
                                .iter()
                                .filter_map(|e| match e {
                                    ast::Entry::Statement(f) => {
                                        f.left.as_name().map(|n| n.name.as_str())
                                    }
                                    _ => None,
                                })
                                .collect();
                            Some(format!("{{ {} }}", names.join(", ")))
                        }
                        _ => None,
                    };
                    match (fields, comment_above(ast::line(st.span))) {
                        (Some(f), Some(c)) => format!("{f}: {c}"),
                        (Some(f), None) => f,
                        (None, Some(c)) => c,
                        (None, None) => stmt,
                    }
                };
                let list = n.name == "List";
                let d = Def {
                    group: if list { "lists" } else { "structs" }.into(),
                    name: n.name.to_string(),
                    answer: cut(&answer, 160),
                    runs: false,
                };
                if list {
                    lists.push(d)
                } else {
                    structs.push(d)
                }
            }
            _ => {}
        }
    }
    let mut out = lists;
    out.extend(structs);
    out.extend(tags);
    for (group, fields) in VALUE_FIELDS {
        for (name, what) in *fields {
            out.push(Def {
                group: group.to_string(),
                name: name.to_string(),
                answer: what.to_string(),
                runs: false,
            });
        }
    }
    out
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
            if !out.iter().any(|q| *q == n.name) {
                out.push(n.name.to_string())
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
        K::Concat { parts, .. } => {
            for x in parts {
                names_in(x.inner(), out);
            }
        }
        K::Repeat { group, count } => {
            names_in(group, out);
            names_in(count, out);
        }
        K::Struct { entries } => {
            for en in entries {
                match en {
                    ast::Entry::Statement(st) => names_in(&st.right, out),
                    ast::Entry::Copy { from, .. } => names_in(from, out),
                    ast::Entry::Rule(r) => names_in(&r.value, out),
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

/// The Rust of a program that makes no name visible to Rust itself, shown as if each of its
/// names that has a Rust form were visible (whole, types, impls), with a comment first saying
/// so and naming each name that has none, with the compiler's reason. `None` when the program
/// makes a name visible, or does not parse (then `rust_of_in` says why).
///
/// Rust sees only the names a program makes visible (`name.build.visible: true;`, section
/// 12): this is what the Rust panes show of one that makes none visible, so that its types
/// and logic are seen as they would be.
pub fn rust_as_if_visible(src: &str, files: Files) -> Option<(String, String, String)> {
    use graph_syntax::book::Item;
    let parsed = graph_syntax::book::parse_program_str(src).ok()?;
    if !graph_compiler::book::settings::visible_in_text(&parsed).is_empty() {
        return None;
    }
    let mut names: Vec<String> = Vec::new();
    for i in &parsed.items {
        let n = match i {
            Item::Statement(s) => s.left.as_name().map(|n| n.name.clone()),
            _ => None,
        };
        if let Some(n) = n {
            if !names.iter().any(|q| *q == *n) {
                names.push(n.to_string());
            }
        }
    }
    // (an included file may make names of its own visible: its Rust is all there is to show)
    let own = rust_of_in(src, files);
    let included = !own.trim().is_empty() && !own.starts_with("//") && !own.contains("compile_error");
    if names.is_empty() {
        return if included { None } else { Some((NOTHING_VISIBLE.into(), String::new(), String::new())) };
    }
    let names: Vec<String> = names.into_iter().take(SHOWN_NAMES).collect();
    let (mut found, mut skipped) = (Vec::new(), Vec::new());
    crate::runner::try_visible_keeping(src, files, &names, &mut found, &mut skipped, &|_, _| true, true);
    let found: Vec<String> = names.iter().filter(|n| found.contains(n)).cloned().collect();
    skipped.sort_by_key(|(n, _)| names.iter().position(|m| m == n));
    let mut head = String::from(
        "// Rust sees nothing of this program: it sees only the names a program makes visible\n\
         // (`name.build.visible: true;`, book section 12).",
    );
    let file = if found.is_empty() {
        None
    } else {
        let lines: String = found.iter().map(|n| format!("{n}.build.visible: true;\n")).collect();
        crate::runner::expansion(&format!("{src}\n{lines}"), files).ok()
    };
    match &file {
        Some(_) => {
            let list: Vec<String> = found.iter().map(|n| format!("`{n}`")).collect();
            head.push_str(&format!(" Below is its Rust as if {} were visible.\n", list.join(", ")));
        }
        None => head.push_str(" None of its names has a Rust form.\n"),
    }
    for (n, why) in &skipped {
        let why = why.lines().next().unwrap_or("").trim();
        let why = why.strip_prefix(&format!("E-UNSUPPORTED: `{n}` is visible to Rust (`{n}.build.visible: true`), but ")).unwrap_or(why);
        head.push_str(&format!("// `{n}` has no Rust form: {why}\n"));
    }
    if names.len() == SHOWN_NAMES {
        head.push_str(&format!("// (the first {SHOWN_NAMES} names only)\n"));
    }
    let Some(file) = file else {
        return Some((head, String::new(), String::new()));
    };
    let (t, i) = split_kinds(&file);
    let whole = format!("{head}\n{}", prettyplease::unparse(&file));
    Some((whole, format!("{head}\n{t}"), format!("{head}\n{i}")))
}

/// The most names `rust_as_if_visible` tries.
const SHOWN_NAMES: usize = 40;

const NOTHING_VISIBLE: &str = "// Rust sees nothing of this program: add `name.build.visible: true;` for each name Rust should see";

/// How many expansions a thread keeps (`expand_text`).
const EXPANSIONS_KEPT: usize = 16;

thread_local! {
    /// The expansions worked out last in this thread, by the files `include` reads and the
    /// program's text, the one used last at the end.
    static EXPANSIONS: std::cell::RefCell<Vec<((usize, usize, String), proc_macro2::TokenStream)>> = Default::default();
}

/// What `graph!` writes for a program's text (`graph_codegen::expand`, no tooling), or the
/// error of its tokens. The same text with the same files is the same Rust: it is lowered
/// once, and kept for the next ask (the Rust panes, the runner and the Rust of one name ask
/// for the same program's Rust in turn).
pub fn expand_text(program: &str, files: Files) -> Result<proc_macro2::TokenStream, String> {
    let fk = match files {
        Files::Read => (0, 0),
        Files::Refused => (1, 0),
        Files::Given(fs) => (2, fs.as_ptr() as usize),
        Files::ReadWith(ps) => (3, ps.as_ptr() as usize),
    };
    let key = (fk.0, fk.1, program.to_string());
    if let Some(out) = EXPANSIONS.with(|e| {
        let mut e = e.borrow_mut();
        let at = e.iter().position(|(k, _)| *k == key)?;
        let kept = e.remove(at);
        let out = kept.1.clone();
        e.push(kept);
        Some(out)
    }) {
        return Ok(out);
    }
    let ts: proc_macro2::TokenStream = program.parse().map_err(|e| format!("{e}"))?;
    let out = graph_codegen::expand(
        graph_compiler::Source::tokens(ts).files(files),
        graph_codegen::Tooling::Without,
    );
    // (an expansion cancelled part way is not the program's: `graph_compiler::book::cancel`)
    if graph_compiler::book::cancel::cancelled_now() {
        return Ok(out);
    }
    EXPANSIONS.with(|e| {
        let mut e = e.borrow_mut();
        if e.len() >= EXPANSIONS_KEPT {
            e.remove(0);
        }
        e.push((key, out.clone()));
    });
    Ok(out)
}

/// `rust_of`, with `include` reading files or refused.
pub fn rust_of_in(src: &str, files: Files) -> String {
    let ts: proc_macro2::TokenStream = match src.parse() {
        Ok(t) => t,
        Err(e) => return format!("error: the program is not Rust tokens: {e}"),
    };
    // Rust sees only the names the program makes visible (section 12)
    let visible = graph_syntax::book::parse_program(ts.clone())
        .map(|p| {
            !graph_compiler::book::settings::visible_in_text(&p).is_empty()
                || p.items.iter().any(|i| matches!(i, graph_syntax::book::Item::Include(_)))
        })
        .unwrap_or(true);
    if !visible {
        return NOTHING_VISIBLE.into();
    }
    drop(ts);
    let out = match expand_text(src, files) {
        Ok(out) => out,
        Err(e) => return format!("error: the program is not Rust tokens: {e}"),
    };
    match syn::parse2::<syn::File>(out.clone()) {
        // (an `include` of a file that makes nothing visible: Rust sees nothing either)
        Ok(f) if f.items.is_empty() => NOTHING_VISIBLE.into(),
        Ok(f) => prettyplease::unparse(&f),
        Err(_) => out.to_string(),
    }
}

// ---------------------------------------------------------------- completion

/// The sets that come with the language (section 2), for completion.
const BUILTIN_SETS: &[&str] = &["Number", "Str", "Id"];

/// The REPL's commands, for completion.
const COMMANDS: &[&str] = &[
    ":defs", ":undo", ":drop", ":left", ":steps", ":rust", ":help",
];

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Where the expression that ends at `end` (just before a `.` or a `:`) starts: back over
/// names, paths, positions and anything in brackets, to the first thing at the same depth
/// that is not part of it.
fn expr_start(s: &str, end: usize) -> usize {
    let chars: Vec<(usize, char)> = s[..end].char_indices().collect();
    let mut depth = 0i32;
    let mut in_text = false;
    let mut i = chars.len();
    while i > 0 {
        let (at, c) = chars[i - 1];
        if in_text {
            if c == '"' {
                in_text = false;
            }
        } else if c == '"' {
            in_text = true;
        } else if matches!(c, ')' | ']' | '}') {
            depth += 1;
        } else if matches!(c, '(' | '[' | '{') {
            if depth == 0 {
                return at + c.len_utf8();
            }
            depth -= 1;
        } else if depth == 0 && !(is_word_char(c) || c == '.' || c == '^') {
            // `xs .len` is not written; a space ends it unless brackets are open
            return at + c.len_utf8();
        }
        i -= 1;
    }
    0
}

impl Repl {
    /// What may stand at the cursor (Tab completion, in both REPLs): where the word being
    /// written starts, and the words it may become.
    ///
    /// - After `x.`: the fields `x` is known to have, worked out in the session (its own,
    ///   then those its kind has, section 10; the operators last).
    /// - In the braces of `X: { … }`, where a field is named: the given fields of `X` still
    ///   to give.
    /// - Otherwise: the names of the session and of the files loaded, the library's, the
    ///   sets of the language, its words, and the REPL's commands at the start of a line.
    pub fn complete(&self, line: &str, pos: usize) -> (usize, Vec<String>) {
        let mut pos = pos.min(line.len());
        while !line.is_char_boundary(pos) {
            pos -= 1;
        }
        let before = &line[..pos];
        let start = before
            .char_indices()
            .rev()
            .take_while(|(_, c)| is_word_char(*c))
            .last()
            .map_or(pos, |(i, _)| i);
        let word = &before[start..];
        let keep = |names: Vec<String>| -> Vec<String> {
            let mut out: Vec<String> = Vec::new();
            for n in names {
                if n.starts_with(word) && n != word && !out.contains(&n) {
                    out.push(n);
                }
            }
            out
        };
        // a command
        if before.trim_start().starts_with(':') && !before.contains(' ') {
            let typed = before.trim_start();
            let s = before.len() - typed.len();
            let cs = COMMANDS
                .iter()
                .filter(|c| c.starts_with(typed) && **c != typed)
                .map(|c| c.to_string())
                .collect();
            return (s, cs);
        }
        let head = &before[..start];
        // a field: after `x.`
        if head.ends_with('.') && !head.ends_with("..") {
            let dot = head.len() - 1;
            let s = expr_start(head, dot);
            let base = head[s..dot].trim();
            if base.is_empty() {
                return (start, vec![]);
            }
            // in a hole of `f"…"`, a text in the code has its quotes escaped
            let names = self.fields_of_expr(&base.replace("\\\"", "\""), false);
            return (start, keep(names));
        }
        // a field still to give, in the braces of `X: { … }`
        if let Some(open) = open_brace(head) {
            let inside = &head[open + 1..];
            let at_name = inside.trim_end().is_empty() || inside.trim_end().ends_with(',');
            let left = head[..open].trim_end();
            if at_name && left.ends_with(':') {
                let before_amp = left[..left.len() - 1].trim_end();
                let s = expr_start(before_amp, before_amp.len());
                let base = before_amp[s..].trim();
                // `X: {` narrows `X` unless `X` starts a statement or a field (`x: {` writes
                // the braces of `x`)
                let prev = before_amp[..s].trim_end();
                let starts = prev.is_empty() || prev.ends_with([';', ',', '{']);
                if !base.is_empty() && !starts {
                    let written = written_names(inside);
                    let names: Vec<String> = self
                        .fields_of_expr(base, true)
                        .into_iter()
                        .filter(|n| !written.contains(n))
                        .collect();
                    return (start, keep(names));
                }
            }
        }
        if word.is_empty() {
            return (start, vec![]);
        }
        (start, keep(self.names_here()))
    }

    /// The fields of the value an expression writes, worked out in the session; with
    /// `to_give`, the given fields it still waits for.
    fn fields_of_expr(&self, base: &str, to_give: bool) -> Vec<String> {
        // a question about the session, not a statement of it
        if ast::parse_expr_str(base).is_err() {
            return vec![];
        }
        let Ok(p) = self.build(Some(&format!("__complete: {base};"))) else {
            return vec![];
        };
        let r = if to_give {
            p.fields_to_give("__complete")
        } else {
            p.field_names("__complete")
        };
        r.unwrap_or_default()
    }

    /// Every name a bare word may be here, sorted.
    fn names_here(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for it in self.statements() {
            match it {
                ast::Item::Statement(st) => {
                    if let ast::Left::Pattern(p) = &st.left {
                        for n in p.names() {
                            names.push(n.name.to_string());
                        }
                    }
                }
                ast::Item::ExternRustFn(e) => names.push(e.name.name.to_string()),
                ast::Item::ExternType(e) => names.push(e.name.name.to_string()),
                _ => {}
            }
        }
        for d in library_defs() {
            if matches!(d.group.as_str(), "lists" | "structs" | "ids") {
                names.push(d.name);
            }
        }
        names.extend(BUILTIN_SETS.iter().map(|s| s.to_string()));
        names.extend(ast::RESERVED.iter().map(|s| s.to_string()));
        names.extend(["true", "false"].iter().map(|s| s.to_string()));
        names.retain(|n| !n.starts_with("__"));
        names.sort();
        names.dedup();
        names
    }
}

/// The `{` the cursor is inside, nearest first, when there is one.
fn open_brace(s: &str) -> Option<usize> {
    let mut depth = 0i32;
    let mut in_text = false;
    for (i, c) in s.char_indices().rev() {
        if in_text {
            if c == '"' {
                in_text = false;
            }
            continue;
        }
        match c {
            '"' => in_text = true,
            '}' | ')' | ']' => depth += 1,
            '(' | '[' if depth > 0 => depth -= 1,
            '(' | '[' => return None,
            '{' if depth > 0 => depth -= 1,
            '{' => return Some(i),
            _ => {}
        }
    }
    None
}

/// The field names already written in braces (`w: 1, h` gives `w`).
fn written_names(inside: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut word = String::new();
    let chars: Vec<char> = inside.chars().collect();
    for (k, &c) in chars.iter().enumerate() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        if depth == 0 && is_word_char(c) {
            word.push(c);
        } else {
            if depth == 0 && c == ':' && !word.is_empty() && chars.get(k + 1) != Some(&':') {
                out.push(word.clone());
            }
            if !c.is_whitespace() || depth != 0 {
                word.clear();
            }
        }
    }
    out
}

// ---------------------------------------------------------------- the Rust of one name

/// The Rust `graph!` writes for one name of a program, as if the program made it visible
/// (`name.build.visible: true;` is added and the expansion made the same way as `rust_of_in`): the
/// whole expansion, and the items about the name (the struct or enum or constant it
/// becomes, and its `impl`s) with every item of the expansion they name, followed in turn.
pub struct RustOf {
    pub whole: String,
    pub focused: String,
    /// `focused` parted (`split_kinds`): its types, and its impls and helpers.
    pub types: String,
    pub impls: String,
    /// `whole` parted the same way.
    pub whole_types: String,
    pub whole_impls: String,
    /// The Rust names of the items about the name itself.
    pub items: Vec<String>,
    /// For a set (a name whose Rust form is a type alias): the parts of the structs that
    /// use it, as if they were visible too: each one's inputs and its door (its refusals,
    /// `new`, and the setters of the fields that read the set). Empty otherwise.
    pub uses: String,
    /// Those fields, `struct.field`.
    pub used_by: Vec<String>,
}

/// `RustOf` for `name`, or the compiler's error (why it has no Rust form).
pub fn rust_for(src: &str, files: Files, name: &str) -> Result<RustOf, String> {
    let already = graph_syntax::book::parse_program_str(src)
        .map(|p| graph_compiler::book::settings::visible_in_text(&p).iter().any(|n| n == name))
        .unwrap_or(false);
    let program = if already {
        src.to_string()
    } else {
        format!("{src}\n{name}.build.visible: true;\n")
    };
    let out = expand_text(&program, files).map_err(|e| format!("the program is not Rust tokens: {e}"))?;
    let file = syn::parse2::<syn::File>(out.clone()).map_err(|_| out.to_string())?;
    // an error the expansion carries (`compile_error!`) is the answer
    let text = out.to_string();
    if let Some(at) = text.find("compile_error") {
        let msg = text[at..]
            .split('"')
            .nth(1)
            .unwrap_or("it has no Rust form")
            .replace("\\\"", "\"");
        return Err(msg);
    }
    let whole = prettyplease::unparse(&file);
    let camel = graph_compiler::book::lower::upper_camel(name);
    let test = format!("is_{}", graph_compiler::book::lower::snake_case(name));
    let (focused, items) = focused_items(&file, &[name.to_string(), camel.clone(), test]);
    // a set: what the structs that use it make of it
    // (a type alias, or a set's own type: `pub struct Count(i32)`)
    let is_set = file.items.iter().any(|i| match i {
        syn::Item::Type(t) => t.ident == camel,
        syn::Item::Struct(s) => s.ident == camel && matches!(&s.fields, syn::Fields::Unnamed(u) if u.unnamed.len() == 1),
        _ => false,
    });
    let (uses, used_by) = if is_set { set_uses(src, files, name) } else { (String::new(), Vec::new()) };
    let (types, impls) = match syn::parse_file(&focused) {
        Ok(f) => split_kinds(&f),
        Err(_) => (focused.clone(), String::new()),
    };
    let (whole_types, whole_impls) = split_kinds(&file);
    Ok(RustOf {
        whole,
        focused,
        types,
        impls,
        whole_types,
        whole_impls,
        items,
        uses,
        used_by,
    })
}

/// The structs of the program whose fields read the set `name` (`p: { n, … }` for `n`,
/// `q: { c: Count, … }` for `Count`), expanded as if they were visible: of each, its inputs'
/// struct and its door (the refusals, `new`, and the setters of those fields), laid out; and
/// the fields, `struct.field`. Nothing when no struct reads it or they have no Rust form.
fn set_uses(src: &str, files: Files, name: &str) -> (String, Vec<String>) {
    use graph_syntax::book::{Entry, ExprKind, Item};
    let Ok(parsed) = graph_syntax::book::parse_program_str(src) else {
        return (String::new(), Vec::new());
    };
    let reads = |e: &graph_syntax::book::Expr| {
        e.to_string()
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|w| w == name)
    };
    let mut fields: Vec<(String, String)> = Vec::new();
    for it in &parsed.items {
        let Item::Statement(st) = it else { continue };
        let (Some(t), ExprKind::Struct { entries }) = (st.left.as_name(), &st.right.kind) else {
            continue;
        };
        if t.name == name {
            continue;
        }
        // inside the braces a field's name is the field: `twice: count * 2` reads the field
        // `count`, which `{ count, … }` gave the set's value (`^count`)
        let own: Vec<&str> = entries
            .iter()
            .filter_map(|e| match e {
                Entry::Statement(f) => f.left.as_name().map(|n| n.name.as_str()),
                _ => None,
            })
            .collect();
        for e in entries {
            if let Entry::Statement(f) = e {
                if let Some(fname) = f.left.as_name() {
                    let outer = matches!(&f.right.kind, ExprKind::Outer { name: n, .. } if n.name == name);
                    if outer || (!own.contains(&name) && reads(&f.right)) {
                        fields.push((t.name.to_string(), fname.name.to_string()));
                    }
                }
            }
        }
    }
    if fields.is_empty() {
        return (String::new(), Vec::new());
    }
    let mut structs: Vec<String> = fields.iter().map(|(t, _)| t.clone()).collect();
    structs.dedup();
    let visible = graph_compiler::book::settings::visible_in_text(&parsed);
    let mut program = src.to_string();
    for t in &structs {
        if !visible.contains(t) {
            program.push_str(&format!("\n{t}.build.visible: true;"));
        }
    }
    program.push('\n');
    let Ok(out) = expand_text(&program, files) else {
        return (String::new(), Vec::new());
    };
    if out.to_string().contains("compile_error") {
        // one of them has no Rust form: each alone, keeping those that have one
        if structs.len() > 1 {
            let mut text = String::new();
            let mut by = Vec::new();
            for t in &structs {
                let one: Vec<&(String, String)> = fields.iter().filter(|(s, _)| s == t).collect();
                let (u, b) = set_uses_of(src, files, name, t, &one);
                text.push_str(&u);
                by.extend(b);
            }
            return (text, by);
        }
        return (String::new(), Vec::new());
    }
    let Ok(file) = syn::parse2::<syn::File>(out) else {
        return (String::new(), Vec::new());
    };
    door_parts(&file, &fields)
}

/// `set_uses` for one struct `t`, made visible alone.
fn set_uses_of(src: &str, files: Files, _name: &str, t: &str, fields: &[&(String, String)]) -> (String, Vec<String>) {
    let program = format!("{src}\n{t}.build.visible: true;\n");
    let Ok(out) = expand_text(&program, files) else {
        return (String::new(), Vec::new());
    };
    if out.to_string().contains("compile_error") {
        return (String::new(), Vec::new());
    }
    let Ok(file) = syn::parse2::<syn::File>(out) else {
        return (String::new(), Vec::new());
    };
    let owned: Vec<(String, String)> = fields.iter().map(|x| (*x).clone()).collect();
    door_parts(&file, &owned)
}

/// Of each struct of `fields` in an expansion: its inputs' struct, and the refusals, `new`
/// and the setters of those fields of its `impl`, in its module.
fn door_parts(file: &syn::File, fields: &[(String, String)]) -> (String, Vec<String>) {
    let mut items = Vec::new();
    let mut used_by = Vec::new();
    let mut structs: Vec<&String> = fields.iter().map(|(t, _)| t).collect();
    structs.dedup();
    for t in structs {
        let camel = graph_compiler::book::lower::upper_camel(t);
        let inputs = format!("{camel}Inputs");
        let setters: Vec<String> = fields.iter().filter(|(s, _)| s == t).map(|(_, f)| format!("set_{f}")).collect();
        let Some(m) = file.items.iter().find_map(|i| match i {
            syn::Item::Mod(m) if m.ident == t.as_str() || m.ident == format!("r#{t}") => m.content.as_ref(),
            _ => None,
        }) else {
            continue;
        };
        let mut kept = Vec::new();
        for it in &m.1 {
            match it {
                syn::Item::Struct(s) if s.ident == inputs => kept.push(it.clone()),
                syn::Item::Impl(imp) if imp.trait_.is_none() && matches!(&*imp.self_ty, syn::Type::Path(p) if p.path.is_ident(&camel)) => {
                    let mut imp = imp.clone();
                    imp.items.retain(|ii| match ii {
                        syn::ImplItem::Const(c) => quote::quote!(#c).to_string().contains("Refusal"),
                        syn::ImplItem::Fn(f) => {
                            let n = f.sig.ident.to_string();
                            n == "new" || setters.contains(&n)
                        }
                        _ => false,
                    });
                    if !imp.items.is_empty() {
                        kept.push(syn::Item::Impl(imp));
                    }
                }
                _ => {}
            }
        }
        if kept.is_empty() {
            continue;
        }
        let ident: syn::Ident = syn::parse_str(t).unwrap_or_else(|_| syn::Ident::new_raw(t, proc_macro2::Span::call_site()));
        items.push(syn::parse_quote! { mod #ident { #(#kept)* } });
        used_by.extend(fields.iter().filter(|(s, _)| s == t).map(|(s, f)| format!("{s}.{f}")));
    }
    if items.is_empty() {
        return (String::new(), Vec::new());
    }
    let f = syn::File { shebang: None, attrs: vec![], items };
    (prettyplease::unparse(&f), used_by)
}

/// The name an item defines, and for an `impl` the type it is for.
fn item_name(it: &syn::Item) -> Option<String> {
    Some(match it {
        syn::Item::Struct(s) => s.ident.to_string(),
        syn::Item::Enum(e) => e.ident.to_string(),
        syn::Item::Const(c) => c.ident.to_string(),
        syn::Item::Static(c) => c.ident.to_string(),
        syn::Item::Fn(f) => f.sig.ident.to_string(),
        syn::Item::Type(t) => t.ident.to_string(),
        syn::Item::Trait(t) => t.ident.to_string(),
        syn::Item::Mod(m) => m.ident.to_string(),
        syn::Item::Impl(i) => match &*i.self_ty {
            syn::Type::Path(p) => p.path.segments.last()?.ident.to_string(),
            _ => return None,
        },
        syn::Item::Macro(m) => {
            // `impl_graph!(Name, …)`: about its first argument
            let t = m.mac.tokens.to_string();
            t.split(|c: char| c == ',' || c.is_whitespace()).next()?.to_string()
        }
        _ => return None,
    })
}

/// The items of an expansion about `names` (in any module), and those they name, in turn.
fn focused_items(file: &syn::File, names: &[String]) -> (String, Vec<String>) {
    use quote::ToTokens;
    // every item, with the module it is in
    fn flat<'a>(items: &'a [syn::Item], out: &mut Vec<&'a syn::Item>) {
        for it in items {
            match it {
                syn::Item::Mod(m) if m.content.is_some() => flat(&m.content.as_ref().unwrap().1, out),
                syn::Item::Const(c) if c.ident == "_" => {
                    // `const _: () = { … };`: its items
                    if let syn::Expr::Block(b) = &*c.expr {
                        let inner: Vec<syn::Item> = b
                            .block
                            .stmts
                            .iter()
                            .filter_map(|s| match s {
                                syn::Stmt::Item(i) => Some(i.clone()),
                                _ => None,
                            })
                            .collect();
                        let leaked: &'a [syn::Item] = Box::leak(inner.into_boxed_slice());
                        flat(leaked, out);
                    }
                }
                other => out.push(other),
            }
        }
    }
    let mut all = Vec::new();
    flat(&file.items, &mut all);
    let named: Vec<Option<String>> = all.iter().map(|i| item_name(i)).collect();
    let words = |it: &syn::Item| -> std::collections::BTreeSet<String> {
        let mut out = std::collections::BTreeSet::new();
        fn walk(ts: proc_macro2::TokenStream, out: &mut std::collections::BTreeSet<String>) {
            for t in ts {
                match t {
                    proc_macro2::TokenTree::Ident(i) => {
                        out.insert(i.to_string());
                    }
                    proc_macro2::TokenTree::Group(g) => walk(g.stream(), out),
                    _ => {}
                }
            }
        }
        walk(it.to_token_stream(), &mut out);
        out
    };
    let mut take = vec![false; all.len()];
    let mut queue: Vec<String> = names.to_vec();
    let mut seen: std::collections::BTreeSet<String> = Default::default();
    let mut own = Vec::new();
    while let Some(n) = queue.pop() {
        if !seen.insert(n.clone()) {
            continue;
        }
        for (k, it) in all.iter().enumerate() {
            if take[k] || named[k].as_deref() != Some(n.as_str()) {
                continue;
            }
            take[k] = true;
            if names.contains(&n) && !own.contains(&n) {
                own.push(n.clone());
            }
            for w in words(it) {
                if named.iter().any(|x| x.as_deref() == Some(w.as_str())) {
                    queue.push(w);
                }
            }
        }
    }
    let items: Vec<syn::Item> = all
        .iter()
        .zip(&take)
        .filter(|(_, t)| **t)
        .map(|(i, _)| (*i).clone())
        .collect();
    let f = syn::File {
        shebang: None,
        attrs: vec![],
        items,
    };
    (prettyplease::unparse(&f), own)
}

/// An expansion parted in two, each laid out by prettyplease: its types (the shapes of the
/// data: structs, enums, type aliases, constants and statics) and its impls (the logic:
/// `impl` blocks, functions, the macros that write impls, traits). The items of its modules
/// are taken out of them; `use` lines are left out.
pub fn split_kinds(file: &syn::File) -> (String, String) {
    fn walk(items: &[syn::Item], types: &mut Vec<syn::Item>, impls: &mut Vec<syn::Item>) {
        for it in items {
            match it {
                syn::Item::Mod(m) => {
                    if let Some((_, inner)) = &m.content {
                        walk(inner, types, impls);
                    }
                }
                syn::Item::Use(_) => {}
                syn::Item::Struct(_)
                | syn::Item::Enum(_)
                | syn::Item::Type(_)
                | syn::Item::Union(_)
                | syn::Item::Static(_) => types.push(it.clone()),
                syn::Item::Const(c) if c.ident != "_" => types.push(it.clone()),
                other => impls.push(other.clone()),
            }
        }
    }
    let (mut types, mut impls) = (Vec::new(), Vec::new());
    walk(&file.items, &mut types, &mut impls);
    let out = |items: Vec<syn::Item>| prettyplease::unparse(&syn::File { shebang: None, attrs: vec![], items });
    (out(types), out(impls))
}

/// The Rust of a program (`rust_of_in`), and the same parted (`split_kinds`).
pub fn rust_split(src: &str, files: Files) -> (String, String, String) {
    if let Some(shown) = rust_as_if_visible(src, files) {
        return shown;
    }
    let whole = rust_of_in(src, files);
    match syn::parse_file(&whole) {
        Ok(f) => {
            let (t, i) = split_kinds(&f);
            (whole, t, i)
        }
        Err(_) => (whole.clone(), whole, String::new()),
    }
}
