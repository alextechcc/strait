//! The evaluator: names, statements, structs, lists and fields (book sections 2 to 4).
//!
//! Nothing is worked out until it is asked for. A name of the file is worked out the first
//! time it is used, a field the first time it is read (per struct value), and both are kept.

use super::val::*;
use super::Error;
use crate::cx::{Cx, TagKey, Term};
use crate::value::{range, rat, Desc, TermId, Value};
use graph_syntax::book as ast;
use proc_macro2::Span;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
/// (the evaluator's own tables are keyed by what it makes itself: hashed fast, `FxHasher`)
type HashMap<K, V> = FastMap<K, V>;
use std::rc::Rc;

pub type R<T> = Result<T, Error>;

/// What an id made by the program is told apart by: where `id` is written (line, and column
/// mixed with the name it is shown by), and for `id[k]` the key and the place it is made in
/// (`Place::key`, 0 for none).
pub type IdKey = (usize, usize, Option<(Value, u64)>);

pub fn line_of(span: Span) -> usize {
    ast::line(span)
}

pub fn err<T>(code: &'static str, span: Span, msg: impl Into<String>) -> R<T> {
    Err(Error::new(code, span, msg))
}

pub fn unsupported<T>(span: Span, what: &str) -> R<T> {
    err("E-UNSUPPORTED", span, format!("not built yet: {what}"))
}

pub enum Source {
    /// `name: right` (or `right -> name`).
    Stmt(Rc<ast::Statement>),
    /// A pattern on the left that makes this name among others.
    Pat(Rc<ast::Statement>),
}

pub enum DefState {
    Todo,
    Busy,
    Done(V),
}

/// A name of the file: every statement about it, as pieces of one definition.
pub struct NameDef {
    pub name: String,
    pub sources: Vec<Source>,
    pub state: RefCell<DefState>,
    pub used: Cell<bool>,
    /// A name of the library (`graphlang.graph`), not of the program.
    pub lib: bool,
    /// The library's `include "main.graph" as main;`: a name of the library whose braces
    /// are read where the program's own statements are (`load_library`).
    pub in_program: bool,
    pub span: Span,
    /// The file it is written in: 0 for the program's own, else an included file's scope
    /// (section 3: a file is a scope of its own).
    pub scope: usize,
}

/// Where a term for a value not known comes from.
#[derive(Clone)]
pub enum Origin {
    /// A field (or position) of a value not known.
    Field(TermId, Value),
    /// Some member of a set, with nothing else known about it.
    Sym,
}

/// What a name written at a place means (section 3, "Where a name is looked for").
#[derive(Clone)]
pub enum Meaning {
    /// A field of the struct whose braces it is written in (or of another piece of the same
    /// definition): the field of `this`, the value being worked out.
    Field(Rc<StructV>),
    /// A field of a use the value interpreter works out as a frame of slots (`interp.rs`):
    /// as `Field`, of that use.
    Slot(Rc<super::interp::UseFrame>),
    /// The value of a member of a struct being walked (`v` of `for [k, v] in s`): a field,
    /// worked out when read.
    Member(Rc<StructV>, String),
    /// A name a pattern made: a `match` arm's or a `for`'s.
    Local(V),
    /// A name of a file or of the library (`defs[i]`), found from a file (`file`) or from the
    /// library's own scope.
    Def { i: usize, file: bool },
    /// None of those: a set of the language, a Rust item, or nothing (or `^` naming further
    /// out than any).
    Outside,
}

/// The parts of the evaluator's state that belong to the place being worked out, saved and
/// restored around the work on a name of the file.
pub struct Ctx {
    pub lenient: u32,
    pub residual: u32,
    pub over_set: u32,
    pub declare: u32,
    pub active: Vec<(usize, Sym)>,
}

/// An exported struct being lowered (`lower.rs`): the names of the file it reads as values
/// (`n` of `n: Int32;`, read by `foo: { a: n * 2 }`) are its inputs, one value each,
/// the field of the struct of the same name (`Out: { n, a: foo.a }`).
#[derive(Clone, Default)]
pub struct ExportReads {
    /// The name of the struct being lowered.
    pub name: String,
    /// The term of the struct being lowered.
    pub inst: TermId,
    /// Its fields.
    pub fields: Vec<String>,
    /// The field being worked out, which the reads below are made through.
    pub through: String,
    /// The names of the file it reads as values that are not fields of it, each with the
    /// field that reads it and where.
    pub unlisted: Vec<(String, String, Span)>,
    /// The copies of the sets of names of the file given to it (`own_copy`): where each is,
    /// the name's index, the copy (kept, so that its place is not another's) and the set.
    pub sets: Vec<(usize, usize, V, V)>,
    /// The structs of the file it reads that are not fields of it, each with the field that
    /// reads it (a field of one that nothing decides is an input it does not list).
    pub structs: Vec<(String, String)>,
    /// The values of the structs of the file it reads (`structs`), each as read: a field
    /// of one is that struct's field (`foo_s` of `foo: { s: Pos }`), not a member made
    /// where it is read.
    pub struct_values: Vec<Rc<StructV>>,
    /// The terms given to structs made where they are read, as their fields are read
    /// (`inst`): a field of one is not a field of anything Rust gives (`anonymous`).
    pub made_insts: Vec<TermId>,
    /// The names of the file it reads whose values are sets of maps (`map_set_name`).
    pub map_reads: Vec<String>,
    /// Its fields that list a name of the file (`n` of `{ n }`, `n: ^n`): the others of
    /// those names are fields of its own.
    pub listing: Vec<String>,
    /// A name of the file it reads (through `through`, at the place) that is also a field of
    /// its own: one name read two ways (`clash_error`).
    pub clash: Option<(String, String, Span, Span)>,
}

pub struct Ev {
    /// An exported struct being lowered, and what it reads of the file (`ExportReads`).
    pub export_reads: Option<ExportReads>,
    /// Whether a struct of a definition that does not depend on the place it is written has
    /// a value, by its pieces (`strict.rs`): `None` it has, `Some(why)` it is empty.
    pub strict_memo: HashMap<Vec<(usize, Vec<String>)>, Option<String>>,
    /// Whether two struct sets of definitions that do not depend on the place they are
    /// written share no member (`sets.rs`, `disjoint`), by their pieces and the way to read
    /// (`memo_prefix`): the same question has the same answer wherever it is asked. Only an
    /// answer found without meeting a question being answered (`assume_hits`) is kept.
    pub disjoint_memo: HashMap<(Vec<(usize, Vec<String>)>, Vec<(usize, Vec<String>)>, u8), bool>,
    /// How many times a membership question was met inside its own answer (`assuming`).
    pub assume_hits: usize,
    /// The name being read is the left of `:` with braces on its right (`eval_inner`): a
    /// struct of a definition is given as it is (`lookup_held`).
    pub raw_top: bool,
    /// The walk each `[…, ..xs, …]` of the source is short for, reading its list of parts
    /// from a name (`listsets.rs`, `concat_walk`), by the walk's address and place.
    pub concat_walks: HashMap<(usize, usize, usize), Rc<ast::Expr>>,
    /// The scopes of braces of the structs whose fields were worked out last, each in a place
    /// found from the struct, the braces and the scope around (`braces_scope`).
    pub braces_scopes: Vec<Option<Env>>,
    /// The same, for a struct held in a field and asked as a set of structs, whose own open
    /// fields narrow only it (`strict.rs`, `open_fields_state`).
    pub open_memo: HashMap<Vec<(usize, Vec<String>)>, Option<String>>,
    pub cx: Cx,
    pub file: Env,
    pub defs: Vec<Rc<NameDef>>,
    pub by_name: HashMap<String, usize>,
    /// Each included file's scope, by its id (section 3): the names it defines, the files it
    /// includes, the names it sees (its own, then those of the files it includes), and its
    /// place to look names up from. Index 0 is the program's own file (`by_name`, `file`).
    pub scope_names: Vec<HashMap<String, usize>>,
    pub scope_uses: Vec<Vec<usize>>,
    pub scope_seen: Vec<FastMap<String, usize>>,
    /// What `meaning_narrowed` found of a name in `by_name` (0), `lib_by_name` (1) or a
    /// scope's `scope_seen` (its number + 2), by the name kept once: let go of whenever one of
    /// those changes.
    pub name_index: RefCell<FastMap<(usize, Sym), Option<usize>>>,
    /// Each scope's Rust module (the included file's name), if it has one.
    pub scope_modules: Vec<Option<String>>,
    /// Each scope's file text, when known (the program's own is `BookProgram::source`).
    pub scope_texts: Vec<Option<std::rc::Rc<str>>>,
    /// A place in each scope's file (its first statement): an error met in another file is
    /// told at the program's own place that led there (`in_own_text`).
    pub scope_places: HashMap<usize, Span>,
    /// A place in each included file's text and how an error names that file (a file of
    /// `include ["a.graph", "b.graph"]` other than the first is in the scope of the first).
    pub file_places: Vec<(Span, String)>,
    /// The files read as more statements of the program's own file (`tuning.graph`; the
    /// root's `include ["main.graph", "tuning.graph"] as main;`).
    pub parts: Vec<ast::ProgramPart>,
    /// The `include` statement that made each included file's scope (the first, when the
    /// file is included again).
    pub scope_includes: HashMap<usize, Span>,
    pub scope_envs: Vec<Env>,
    /// The scope of each condition written at the top of a file (`conds`).
    pub cond_scopes: Vec<usize>,
    pub lits: HashMap<usize, Rc<Lit>>,
    /// The names each literal mentions freely, by its `key` (`strict.rs`, `lit_free`).
    pub lit_free: RefCell<HashMap<usize, Rc<BTreeSet<String>>>>,
    /// Whether a literal mentions a name of the scope it is seen from (`mentions_place`), by
    /// the literal and the scope, while the scope lives.
    pub mentions: RefCell<FastMap<(usize, usize, bool), (std::rc::Weak<EnvNode>, bool)>>,
    pub mentions_mark: Cell<usize>,
    /// The names each statement reads (`settled_fields`), by its address in the source.
    pub stmt_free: RefCell<HashMap<usize, Rc<BTreeSet<String>>>>,
    /// The same for an expression of the source (an arm's result), by its address and where
    /// it is written (`expr_free`).
    pub expr_free: RefCell<HashMap<(usize, usize, usize), Rc<BTreeSet<String>>>>,
    /// `quoted` of each expression asked, by its address (`quoted_of`).
    pub quoted_memo: RefCell<HashMap<usize, Rc<str>>>,
    /// The definition holding each rule written in braces (`rules.rs`, `rule_of`), by the
    /// rule's node and place.
    pub rule_owners: FastMap<(usize, usize, usize), Option<String>>,
    /// The statements whose path begins with a pattern, and the members they give
    /// (`owners.rs`, OPEN_QUESTIONS 149).
    pub owners: super::owners::Owners,
    /// Set while braces that are a piece of the struct around are worked out (`self: { … }`):
    /// their rules read the struct's names (`make_struct`).
    pub rules_beside: bool,
    /// `[S; n]` written with only names of files and of the library (`[Str; _]`), by its
    /// place: the same set wherever it is worked out, so worked out once (`None`: it reads a
    /// name of the place it is written).
    pub same_sets: HashMap<usize, Option<V>>,
    /// Sets written with names of the library and of the language, by where they are written
    /// (`kept_set`); `None` for one that is not such a set. (Each with the statement it is
    /// part of, held so that the expression stays where it is: a key is an address.)
    pub kept_sets: FastMap<usize, (Rc<ast::Statement>, Option<V>)>,
    /// The literal of the library's `List`, what makes a struct a list, found once
    /// (`list_makers`).
    pub list_shape_keys: Option<Rc<Vec<usize>>>,
    /// The ids `id` and `id[k]` made, by the place each is written, and for `id[k]` the key
    /// and the place of the struct it is made in (`tag_value`, `keyed_id`).
    pub made_tags: std::collections::HashMap<IdKey, Value>,
    /// The number the next `Place` is told apart by.
    pub next_place: u64,
    /// Above zero while a field is worked out: an empty set where a value is needed makes the
    /// field empty, and the error comes where the field's value is needed (section 3: "A
    /// computed field may be empty for some inputs").
    pub lenient: u32,
    /// While the hover card writes a set (`inspect.rs`): the definitions (their literals'
    /// keys) of each struct the set is written inside, so that a struct of one of those kinds
    /// is written `Self` rather than again (an `EventHandler`'s `states`), and the program's
    /// values by their names. `None` elsewhere: a set is written in full.
    pub text_selves: Option<Vec<Vec<usize>>>,
    /// The kinds (literal keys) of the structs a view is opening (`view.rs`): a copy of one of
    /// them at another of its steps (a handler's `state`, a member of its `states`), met
    /// inside it, is written `Self`, not worked out again field by field.
    pub view_selves: Vec<Vec<usize>>,
    /// Above zero inside the arm of a `match` decided as the program runs.
    pub residual: u32,
    /// The walks over lists known only as the program runs whose bodies are being worked out
    /// (`for_residual`), by the address of their `for`: one met again twice inside its own
    /// bodies walks a member of a member of a member of a list of no known kind, which has no
    /// end (`html_part` of a list whose members may be lists).
    pub residual_fors: Vec<usize>,
    /// Above zero inside the arms of a `match` over a set kept as a set, with no symbol of its
    /// own, each arm given its part (`split_set`, OPEN_QUESTIONS 123): a field of a definition
    /// asked again there is asked of sets again, as inside a choice made as the program runs
    /// (`again`).
    pub over_set: u32,
    /// The next `for` walks for a struct (`name[k for p in s]: v`): a set that can be listed is
    /// walked in any order there, since a struct's fields have none.
    pub walk_in_braces: bool,
    /// The fields a rule left empty, by rule and field, with what to say (`rules.rs`).
    pub rule_refusals: HashMap<(usize, String), super::rules::RuleRefusal>,
    /// The rules whose member at a key that is not one value (a set of keys, or a key known
    /// only as the program runs) is being worked out (`rules.rs`, `rule_at_key`): the rule,
    /// and the set of the key it was first read at.
    pub rule_sets_open: Vec<(Rc<RuleV>, V)>,
    /// The recurrences over a list being worked out (`rules.rs`, `rule_at_list`): each rule
    /// (by address) and its members at the tails worked out so far, by their lengths, the
    /// window of them.
    pub list_folds: Vec<(usize, std::collections::BTreeMap<usize, R<V>>)>,
    /// The fields of `List` being worked out over lists given later (`residual.rs`,
    /// `res_list_field`), innermost last.
    pub list_field_frames: Vec<super::residual::ListFieldFrame>,
    /// The rules whose members' set is being found by rounds (`rules.rs`,
    /// `rule_set_by_rounds`): each by address, what has been found so far, and whether it was
    /// read again.
    pub rule_frames: Vec<(usize, V, bool)>,
    /// The members of lists given later being worked out (`rules.rs`, `rule_at_kept`): the
    /// rule (by its key's address), the list, and the key.
    pub list_rule_reads: Vec<(usize, TermId, Value)>,
    /// The fields of lists given later worked out where nothing around says more of them
    /// (`residual.rs`, `res_list_field`): by the list's term, the field and what the arms
    /// around knew, with the set the list was in (as written) and what was found.
    pub list_field_memo: HashMap<(TermId, String, Vec<(TermId, bool)>), (String, Span, R<Option<V>>)>,
    /// The templates of fields of `List` over lists given later (`residual.rs`,
    /// `list_field_template`), by the field, the members' set and the answer's set: made, or
    /// found not to be made.
    pub list_field_tpls: HashMap<(String, String, String), Result<usize, super::Error>>,
    /// The set a field of `List` is in for every tail of a list (`residual.rs`,
    /// `list_field_set`), by the field, the members' set, the tails' set and whether it reads
    /// itself only at tails.
    pub list_tails_found: HashMap<(String, String, String, bool), V>,
    /// Whether a field of `List` reads itself, and only at tails, for lists of a set
    /// (`list_field_set`): by the field, the members' set and the list's set.
    pub list_reads_itself: HashMap<(String, String, String), bool>,
    /// The set of a field of `List` read as a step of the list's store (`sum`, `sorted`, …),
    /// and the step, for lists of a set where nothing around says more of them
    /// (`res_list_field`): by the field, the members' set and the list's set.
    pub list_op_sets: HashMap<(String, String, String), (V, crate::value::ListOp)>,
    /// The set each rule that reads its own members says they are in (`rules.rs`,
    /// `rule_declared`), by the rule; and the rules whose set is being worked out.
    pub rule_sets_said: HashMap<usize, V>,
    pub rule_saying: Vec<usize>,
    /// The `fn` each rule that reads its own members at keys from Rust is (`rules.rs`,
    /// `rule_template`): the rule, the set of its key, and the template.
    pub rule_tpls: Vec<(Rc<RuleV>, Rc<crate::value::Desc>, usize)>,
    /// For each template of such a rule: the name of the definition that holds it and the
    /// name of its key, so that what is left writes the step as a read (`fib[n - 1]`,
    /// `left.rs`) and the postlude keeps its answers as its settings say (`lower.rs`).
    pub rule_calls: HashMap<usize, (String, String)>,
    /// Above zero while working out only the set a field says it is in (a struct that combines
    /// with itself, section 8): `match` gives `_`.
    pub declare: u32,
    /// Fields being worked out: (literal, field).
    pub active: Vec<(usize, Sym)>,
    /// Fields of struct values (the value's address, the field) whose question "is what this
    /// value is given known in kind?" is being answered (`given_known_in_kind`).
    pub in_kind: Vec<(usize, String)>,
    pub depth: u32,
    /// The value interpreter (`interp.rs`, DESIGN_OPTIMIZER §12.8): off, on, or run beside
    /// the evaluator and checked against it (`GRAPH_INTERP`).
    pub interp: super::interp::Interp,
    /// How many reads of the value interpreter are being worked out (agreement is checked
    /// at the outermost only), and how deep its uses are nested.
    pub interp_depth: u32,
    pub interp_level: u32,
    /// Whether twins are looked for (`twins.rs`): not on the interpreter's side of an
    /// agreement run, whose values must be its own.
    pub interp_no_twins: bool,
    /// Whether each literal is one the value interpreter works out (`plain_lit`), by its key.
    pub interp_lits: FastMap<usize, bool>,
    /// Whether the braces of each use the interpreter makes join its definition at once
    /// (`joins_braces`), by the braces' literal: the definition it was asked of, and the answer.
    pub interp_joins: FastMap<usize, (Rc<StructV>, bool)>,
    /// What it did: uses read, reads given back to the evaluator, values compared, found to
    /// differ (`GRAPH_BUDGET_REPORT`).
    pub interp_stats: [u64; 4],
    /// Whether the interpreter works a use out as a frame of slots (`interp.rs`, `UseFrame`;
    /// `GRAPH_FRAMES=0` makes each a struct, to compare).
    pub frames_on: bool,
    /// Whether the expression the interpreter works out next is in the tail of a field's one
    /// statement (`interp.rs`, `work_field`), and the read such an expression left there.
    /// The arms of a `match` the interpreter noted as taken (`note_arm_taken`), by the arms
    /// and the arm.
    pub arm_noted: FastSet<(usize, usize)>,
    pub itail: bool,
    pub itail_req: Option<super::interp::TailReq>,
    /// The layout of the uses of each definition with each braces (`Ev::layout`), by the two.
    pub frame_layouts: FastMap<(usize, usize), (Rc<StructV>, Option<Rc<super::interp::Layout>>)>,
    /// The frames made (`interp.rs`), as `made` holds the structs: what they hold is let go
    /// of when the evaluator is (a frame's slots can hold a struct whose scope holds the frame),
    /// and the count of those alive after the record was last cut.
    pub frames_made: (Vec<std::rc::Weak<super::interp::UseFrame>>, usize),
    /// The deepest `depth` allowed now (`strict.rs` lowers it while deciding emptiness).
    pub depth_limit: u32,
    pub pat_memo: HashMap<usize, (Vec<(Sym, V)>, Fit)>,
    /// Vectors a `match` keeps its arms' answers in, used again (`eval_match`).
    pub match_bufs: Vec<(Vec<bool>, Vec<Fit>, Vec<bool>)>,
    /// Vectors of what each piece says of a field, used again (`field_statements`).
    pub said_bufs: Vec<Vec<Option<V>>>,
    /// The shared memo keys (`memo_key_of`) asked last, by where the name asked is kept and
    /// the char before it: a field is asked for by the same name many times, and a key found
    /// here (the same text: checked) is not hashed and looked up again.
    pub key_cache: Box<[Option<Rc<str>>; KEY_CACHE]>,
    /// The reads of a field of a literal noted last (`note_read_of`), by the literal and
    /// where the name is kept.
    pub noted_cache: Box<[(usize, Option<Sym>); super::unused::NOTED_CACHE]>,
    /// Conditions written at the top of the file.
    pub conds: Vec<Rc<ast::Statement>>,
    pub warnings: Vec<Error>,
    /// The program's `// silence: W-…` comments (`silence.rs`): the warnings not given.
    pub silences: Vec<ast::Silence>,
    /// The facts given to the postlude's passes as text (`passes.rs`): kept as long as the
    /// evaluator, which knows a literal by where its tree is.
    pub(crate) pass_givens: Vec<Rc<ast::Expr>>,
    /// The braces each rule is worked out as when read as a use (`interp.rs`, `rule_as_use`).
    pub(crate) rule_uses: Vec<Rc<ast::Expr>>,
    /// How many literals are being made (`literals.rs`): the sugar's own reads are not the
    /// program's (`W-VALUE-READ`).
    pub(crate) making_literal: u32,
    /// What the program reads, for the names and fields nothing reads (`unused.rs`).
    pub unused: super::unused::Unused,
    /// Above zero while an exported name is checked: every field worked out then is read
    /// (Rust reads what an export holds, `unused.rs`).
    pub unused_all: u32,
    /// For each arm of the program's own file that names the rest of a `match` (by its
    /// place): `(never, taken)`, whether some time the match was worked out another arm fit
    /// every value it could be given, and whether some time this arm could be taken. An arm
    /// only ever in the first case is never taken (`warnings`).
    pub rest_arms: HashMap<(usize, usize), (bool, bool, Error)>,
    /// Where the arms of each `match` met are in the text (`eval_match_in`), by where the
    /// arms are kept.
    pub arm_ranges: FastMap<usize, Rc<[Option<(usize, usize)>]>>,
    /// The texts written in the program, each made once (`"…"` in `eval_inner`), by where
    /// the text is kept.
    pub text_lits: FastMap<usize, Rc<str>>,
    /// For each `in` part written `k: v` (by its address): whether what it walks is a
    /// struct (then `k: v` is a field, its name and its value) or not (then it is a member
    /// `k` narrowed by `v`). Set where the walked value is first looked at (`walk_kind`).
    pub walks_struct: HashMap<usize, bool>,
    /// The names of patterns already asked whether they are a slip (`W-PATTERN-NEW-NAME`).
    pub slips_checked: FastSet<(usize, usize, u64)>,
    /// The names read beside a `..` copy already asked about (`lint_copied_name`).
    pub copy_names_checked: std::collections::HashSet<(usize, usize)>,
    /// The patterns (by their address) already asked whether they can never match
    /// (`E-PATTERN-NEVER`, `matching.rs`).
    pub never_checked: std::collections::HashSet<usize>,
    /// The struct patterns (by their address) on the left of a statement that a walk takes
    /// as an arm does: a rule's key (`r[{ order: [Int; _] }]: …`). Each field whose pattern
    /// names nothing is a name of the rule's scope whatever is around (section 4, "Taking
    /// apart"; OPEN_QUESTIONS 145).
    pub left_structs: std::collections::HashSet<usize>,
    /// The name patterns (by their address) being walked that make a name whatever is around:
    /// a field of a struct in `left_structs`, while it is walked.
    pub made_names: Vec<usize>,
    /// Membership questions being answered (a set that mentions itself, section 8).
    pub assuming: Assuming,
    /// Statements of fields being worked out: (struct value, statement).
    pub working: Vec<(usize, usize)>,
    /// How much work the compiler may do for one request (see `Budget`).
    pub budget: Budget,
    /// The arm `_ => never` (or any arm whose result is `never`) a `match` took last, for
    /// the message of an operator that has no value for a pair (`opfields.rs`).
    pub reached_never: Option<Span>,
    /// Why each side of the operator being worked out has no value for its pair.
    pub why_none: Vec<String>,
    /// Why the operator worked out last for a name had no value, while that name is worked
    /// out; kept by name in `never_why_of` when the name is `never`.
    pub never_why: Option<String>,
    pub never_why_of: HashMap<usize, String>,
    /// Why a field of a struct value is empty, where that is more than "it is `never`": by
    /// the struct's address and the field, said where the struct is needed (`strict.rs`).
    pub field_why: HashMap<(usize, String), (std::rc::Weak<StructV>, String)>,
    /// Unions made of two sides' different answers to one operator (by the address of the
    /// union's alternatives), with which side gave which: said where such a value is used
    /// as one value (`opfields.rs`, `combine_answers`).
    /// Numbers written out, and the literal makers of suffixes (`literals.rs`).
    pub literals: super::literals::Literals,
    /// The programs that files' texts, as data, mean (`SyntaxFile`'s `program`, `programs.rs`), by
    /// the data: each worked out once.
    pub programs: super::programs::Programs,
    pub two_answers: HashMap<usize, String>,
    /// How many times a name being worked out was read (a list that reads itself waits).
    pub busy_seen: u64,
    /// The names read while being worked out, one for each such read (`busy_seen`): a read of a
    /// name worked out inside another name's work was answered once that work was done, and is
    /// not counted outside it (`name_value`).
    pub busy_names: Vec<usize>,
    /// Walks of a list that arrives while the program runs whose members are structs with no
    /// run-time form (a component for each row): kept by the term that stands for the list,
    /// and worked out where that list is walked in its turn (`residual.rs`, `for_residual`).
    pub deferred_maps: HashMap<TermId, super::residual::DeferredMap>,
    /// Walks of a range whose end arrives while the program runs (`[e for k in 0..xs.len]`),
    /// kept by the term that stands for the list: a member at a position known is worked out
    /// by itself, `e` for that `k` (`residual.rs`, `range_member`).
    pub range_walks: HashMap<TermId, super::residual::RangeWalk>,
    /// How many arms are being worked out with their facts known, and the fields worked out
    /// meanwhile (`matching.rs`, `with_arm_facts`).
    pub arm_scopes: u32,
    /// The fields of structs that combine with themselves whose set is being built, and what
    /// has been built so far (`build_from_itself`).
    pub fixing: HashMap<(Vec<usize>, String), V>,
    /// The facts the arm about to be taken is worked out with (`matching.rs`), and what the
    /// arms being worked out say of lengths.
    pub arm_known: Vec<(TermId, bool)>,
    /// The names the pattern of the arm about to be taken made when the arms were tried, by
    /// the arm (`matching.rs`, `take_arm`): walking the pattern again makes the same.
    pub kept_binds: Option<(usize, Vec<(Sym, V)>)>,
    pub arm_lengths: Vec<(TermId, bool)>,
    /// What `prove_in_arm` proved under the arms' facts alone, by the goal and those facts,
    /// while the global facts are as many as `arm_proofs_at` (`matching.rs`).
    pub arm_proofs: FastMap<(TermId, Vec<(TermId, bool)>), crate::facts::V3>,
    pub arm_proofs_at: usize,
    pub arm_memo: Vec<(std::rc::Weak<StructV>, MKey)>,
    /// The fields of structs made only of literals, by the literals (`struct_fields`).
    pub fields_cache: FastMap<Vec<usize>, Rc<BTreeSet<String>>>,
    /// The scope of braces given to a statement that writes none (`field_statements`):
    /// never written to.
    pub no_group: Rc<Group>,
    /// The names of the program come first in `defs`; the library's follow.
    pub n_user: usize,
    /// Whether a list that ends fits a struct set, by (list, position, set): a list is asked
    /// once however often a `match` asks. The list is kept alive with its answer.
    pub list_fits: HashMap<(usize, usize, Vec<usize>), (Weakly, Fit)>,
    /// The library's names, each to its definition (whether or not the program hides it).
    pub lib_by_name: HashMap<String, usize>,
    /// The fields the postlude names as settings (`postlude.properties`), once read
    /// (`settings.rs`).
    pub setting_fields: Option<Vec<String>>,
    /// The names of the program Rust sees, found when the program is checked
    /// (`settings.rs`, `visible_names`).
    pub visible: Vec<super::settings::Visible>,
    /// The key of the library's `EventHandler` literal, once looked up (`inputs.rs`,
    /// `event_field`).
    pub handler_key: Option<Option<usize>>,
    /// The patterns of the arms of each literal's `match event`s, by the literal's key
    /// (`inputs.rs`, `hearing`; `takes.rs`).
    pub event_arms: HashMap<usize, Rc<Vec<AstRef<ast::Pattern>>>>,
    /// Above zero while the sets the arms of a `match event` name are worked out as written
    /// (`inputs.rs`, `kinds_named`): a watch there is the value watched, not the changes of it
    /// (`matching.rs`, `pat_set`).
    pub raw_watches: u32,
    /// The arms of a `match event` whose names were checked to name kinds (`inputs.rs`,
    /// `kinds_named`), by where they are written.
    pub event_arms_checked: std::collections::HashSet<usize>,
    /// The program's statements that another of its statements narrows (`Counter` of
    /// `counter: Counter: { id }`), once found (`at_thing_place`).
    pub narrowed_names: Option<Rc<std::collections::HashSet<String>>>,
    /// The definitions (their literals' keys) whose values' run-time records are being made
    /// (`residual.rs`, `record_term`).
    pub recording: Vec<Vec<usize>>,
    /// The structs the prelude writes for `F64` and `F32`, as written (`floats.rs`).
    pub float_defs: [Option<V>; 2],
    /// The library definition being worked out as written rather than in its fast form.
    pub float_writing: Option<String>,
    /// Each known float seen as its struct, by its kind and bits (`floats.rs`).
    pub float_views: HashMap<(super::floats::FKind, u64), Rc<StructV>>,
    /// The library's scope.
    pub lib_env: Env,
    /// A list value seen with the fields the library's `List` writes (`sum`, `sorted`, …),
    /// by (list, position): kept so each field is worked out once per list.
    pub list_views: HashMap<(usize, usize), (Weakly, Rc<StructV>)>,
    /// The regexes read so far (`regex.rs`).
    pub regex_cache: super::regex::RegexCache,
    /// Texts worked out only as written (`texts.rs`): `chars` a list of one text per char,
    /// and `split`, `join`, `replace`, `starts_with`, `ends_with` and `contains` of known texts
    /// from their definitions in `graphlang.graph`, not with Rust's `str`. For the tests that
    /// check the two agree.
    pub texts_as_written: bool,
    /// The expression about to be worked out is the tail of the field being worked out: its
    /// value is the field's (`field_statements`, `eval`).
    pub tail_here: bool,
    /// The field about to be worked out may leave a read in its tail to its caller
    /// (`field_work`, `tail_mode`).
    pub may_tail: bool,
    /// A read left by the tail of a field's work: the field's value is this field of this
    /// struct, worked out next by the loop of `tail_chain`, at the same depth.
    pub tail_req: Option<TailRead>,
    /// The sets `S` of each `S: e` whose `e` left a read to the field's work (`tail_req`), to
    /// be met with the read's value once it is worked out (`tail_chain`).
    tail_sets: Vec<TailSet>,
    /// The two arms each `x is P` stands for, by its place in the source.
    pub is_arms: HashMap<usize, Rc<Vec<ast::Arm>>>,
    /// Templates of structs that combine with themselves, by (definition, field).
    pub self_tpls: HashMap<(Vec<usize>, String), usize>,
    /// For each run-time record made from a struct value (`MkRecord`), the literals of the
    /// struct's definition: how the Rust boundary finds the struct's store.
    pub record_defs: HashMap<TermId, Vec<usize>>,
    /// Questions about a name of the file being answered (section 8: where the check meets
    /// the set again, it takes the question as holding there): (kind, name, what is asked).
    pub asking_names: Vec<(u8, usize, String)>,
    /// The pairs a type's own `both` or `either` is being asked of (`setkinds.rs`): asked
    /// again of the same pair while it works it out, it has no answer there.
    pub asking_own: Vec<(usize, usize, bool)>,
    /// Whether a rule a file added to an operator's table may be about a pair of values the
    /// language answers itself, by the rule and the kinds of the two sides (`opfields.rs`,
    /// `provided_and_added`).
    pub rules_on_provided: HashMap<(usize, u8, u8), bool>,
    /// The prelude's operator tables a statement at the top of a file adds a rule to
    /// (`opfields.rs`, `table_has_added_rules`), found once.
    pub added_tables: Option<std::collections::BTreeSet<String>>,
    /// The last operator's table had no rule about its pair (`opfields.rs`, `table_answer`).
    pub no_rule_hit: bool,
    /// Names of sets that mention themselves being unfolded into a member (`make_member`).
    pub expanding: Vec<usize>,
    /// How deep `show` is writing values inside values.
    pub show_depth: u32,
    /// The view of each list kept as members seen from a position on (`of_gen`), while it
    /// lives (the view holds the list).
    pub of_gens: FastMap<usize, std::rc::Weak<Gen>>,
    /// The lists kept as members found to have a value where they were needed (`need` of a
    /// view of one), while they live.
    pub full_lists: FastMap<usize, std::rc::Weak<ListV>>,
    /// The `rest` of each list kept as members, by the list (kept alive with it):
    /// `list_rest`.
    pub rests: HashMap<usize, (Weakly, Rc<ListV>)>,
    /// Lists written `[T; n]` with `n` known, by the list (kept alive with it): their Rust
    /// form is an array, not a tuple (section 12).
    pub arrays: HashMap<usize, Rc<ListV>>,
    /// The alternative each test `TagIs(_, Alt(i))` asks about, by the test's term: what is
    /// left writes the test as `x is <alternative>` (`left.rs`).
    pub alt_sets: HashMap<TermId, V>,
    /// The sets of names of the file read where no exported struct is being lowered, by
    /// where each is in memory: the name's index (`need` names the value it makes of one).
    pub top_reads: HashMap<usize, usize>,
    /// A value made of a name of the file where one was needed (`n` of `n: Int32;` read as
    /// a number), by its term: the name, for the steps to show it as that input.
    pub sym_names: HashMap<TermId, String>,
    /// How many times a field was asked for while it was being worked out (a field that needs
    /// itself): `check` tells an empty field apart from one it cannot work out.
    pub field_cycles: u64,
    /// How many reads were decided by what an arm around knows: a choice the arm's facts made
    /// (`known_in_arm`), or a field asked again while it is being worked out (`field_begin`).
    /// What an arm gives that is worked out later would know neither (`matching.rs`,
    /// `arm_result`).
    pub arm_reads: u64,
    /// The structs whose field was asked for while it was being worked out, and that field,
    /// newest last (`strict.rs`: a field of a struct being checked that reads a field of the
    /// struct around it, which is being worked out, is not decided there). A field lets go of
    /// the hits on itself once it has its answer: what reads it from then on reads that.
    pub busy_hits: Vec<(*const StructV, String)>,
    /// The places of the program's own text where a field was read while it was being worked
    /// out, and that field (the first few, each place once): an empty value that follows is
    /// told with them (`compile`), since a name that finds the field being written (`{ text }`
    /// inside braces on the right of `text:`, or `text` inside `(join: { … })`, which is
    /// `join`'s own `text`) is far from where the emptiness shows.
    pub self_reads: Vec<(Span, String, String)>,
    /// The names being read that found a field, innermost last (`lookup_held`): where a
    /// field read while it is being worked out was asked from (`self_reads`). Each is
    /// borrowed for as long as it is here.
    pub(crate) name_reads: Vec<*const ast::Name>,
    /// How many `outer_field`s are being worked out (the outermost lets `busy_hits` go).
    pub outer_depth: usize,
    /// The fields being worked out, outermost first (`field_begin` to `field_end`): whether a
    /// field met while it is being worked out was begun before an `outer_field` was.
    pub fields_working: Vec<(*const StructV, Sym)>,
    /// Each `outer_field` being worked out, innermost last: its struct, and how many fields
    /// were being worked out when it began (`fields_working`). A field of another struct, begun
    /// before it and met again inside it, means it cannot be decided there whatever else is
    /// worked out: it stops at once (`OUTER_BUSY`).
    pub outer_stack: Vec<(*const StructV, usize)>,
    /// The fields found to need themselves (`{ n: n - 1 }`) inside a choice made as the
    /// program runs, and where: the arm is empty there, which the Rust boundary refuses.
    /// With the definition whose value was being worked out, once it is known.
    pub needs_itself: Vec<(String, Span, Option<usize>)>,
    /// The sets that mention themselves being unfolded by `view` (by their alternatives).
    pub expanding_sets: Vec<usize>,
    /// For each template of a struct that combines with itself: the literals of its
    /// definition and the fields it is given, in order, so that what is left writes the
    /// step as the struct given its fields (`left.rs`).
    pub call_texts: HashMap<usize, (Vec<usize>, Vec<String>)>,
    /// What each name and field the program writes was found to be, by the place it is
    /// written: kept only while a definition is looked for (`definition.rs`).
    pub uses: Option<HashMap<(usize, usize), super::definition::Noted>>,
    /// The program's `extern` items, by name (`externs.rs`).
    pub externs: HashMap<String, super::externs::Item>,
    /// Values a host gives by name, found when nothing in the program or the language has
    /// the name: the ids of the event runtime's log (`events.rs`), which no text can write.
    pub given: HashMap<String, V>,
    /// (first term, end, statement, its file): terms first..end were made while the
    /// statement was worked out, innermost first (`left.rs`, section 13).
    pub origins: Vec<(usize, usize, Rc<ast::Statement>, super::left::InFile)>,
    /// Why the last struct found to be "may be empty" may be, for the error message
    /// (`strict.rs`).
    pub maybe: String,
    /// The definitions whose emptiness is being decided (their literals), innermost last
    /// (`strict.rs`).
    pub checking: Vec<smallvec::SmallVec<[usize; 4]>>,
    /// The structs whose `checking` entries these are (`strict.rs`).
    pub checking_structs: Vec<Rc<StructV>>,
    /// The struct values this evaluator made, whose memos are emptied when it is dropped.
    pub made: Made,
    /// Each struct value needed so far that has a key, by its key, with the values the key
    /// names kept alive (`twins.rs`).
    pub twins: super::val::FastMap<super::twins::SKey, super::twins::Held>,
    /// How often each definition's values were keyed and found again (`twins.rs`,
    /// `TwinCount`), by its first literal; and whether each literal writes an `id`.
    pub twin_counts: super::val::FastMap<usize, super::twins::TwinCount>,
    pub lit_ids: super::val::FastMap<usize, bool>,
    /// What a struct set's statements say of one field, kept for the next value asked whether
    /// it is in the set, where they read nothing of the value (`fits_struct`): by the set, the
    /// field and the way to read; the set held weakly, so an entry answers only while it lives.
    pub set_field_said: super::val::FastMap<(usize, String, u8, u32, u64), (std::rc::Weak<StructV>, V)>,
    /// How many structs made (`Made::mark`) the next collection waits for (`collect.rs`).
    pub collect_at: u64,
    /// How many values the last collection met (`collect.rs`): the next one's tables are made
    /// that large at once.
    pub collect_nodes: usize,
    /// The definitions (by their literals, scopes and skips: `twins.rs`, `struct_key`) whose
    /// fields given without the others were found to be one value each, with the pieces held.
    pub(crate) fixed_values: FastMap<smallvec::SmallVec<[(usize, usize, usize, bool); 2]>, Vec<Piece>>,
    /// The mark (`Made::mark`) of the last collection, and how many collections since the last
    /// that looked at every struct alive (`collect.rs`, "only what was made since").
    pub collect_young_from: u64,
    pub collect_minors: u32,
    /// While a choice is narrowed (`narrow`): whether each side met (by its `Rc`, held so its
    /// address stays its own) is in the set narrowed by (by its address), as found, so that a
    /// chain of choices (a member read at a set of keys) is asked each side once, not once
    /// for each choice around it.
    pub(crate) choice_fits: Option<(usize, FastMap<usize, (Rc<V>, Fit)>)>,
    /// Set just before a field of a choice's (or union's) own alternative that is itself a
    /// choice is read (`get_field_of`): the choice around already found that none of its
    /// alternatives is a failure beside one that is none, and so none of this one's is.
    pub(crate) alternatives_checked: bool,
    /// A regex being made of a pattern the compiler wrote (`template_set`): not compiled
    /// until a text is asked about with it (`RegexV::re`).
    pub writing_pattern: bool,
    /// How many `A: B` are being met (`refine`): their pieces are kept as written.
    pub refining: u32,
    /// The sets of `builtin`, made once: `Number`, `Str`, `Id`.
    pub builtins: (Option<Rc<Desc>>, Option<Rc<Desc>>, Option<Rc<Desc>>),
    /// The fields of a struct narrowed (`refined_env`) made of whole literals, by them.
    pub refined_names: FastMap<Vec<usize>, Rc<BTreeSet<String>>>,
    /// How large each of the caches kept by address was after it was last let go of what
    /// is gone (`prune_dead`): `list_fits`, `list_views`, `rests`, `twins`.
    pub cache_marks: [usize; 6],
    /// Whether a long list's rests are being checked from its end up (`lists.rs`,
    /// `fits_rests_first`): the checks made then do not start another such walk.
    pub checking_rests: bool,
    /// How many times a host has let go of its work (`BookProgram::let_go_since`): a value
    /// kept for its twins records the last time it was met (`twins.rs`).
    pub round: u64,
    /// Whether a value said to be `in` a list that arrives may be seen through the set of
    /// the list's members: only while the Rust boundary looks at a member of a list Rust
    /// gives, whose test against the list it makes itself (`lower.rs`, `member_conditions`).
    pub listed_tested: bool,
    /// The values seen that way, by their terms: whoever set `listed_tested` makes the test
    /// for each (`lower.rs`, `analyse`), or refuses.
    pub listed_seen: Vec<(TermId, Rc<ListedV>)>,
    /// Whether the program is being made into Rust (`lower.rs`): a value said to be `in` a
    /// list not known is then seen through the list's members only where its test is made.
    pub for_rust: bool,
    /// Above zero while a question is asked of a value's narrowings rather than of the value
    /// (OPEN_QUESTIONS 95): whether a struct has a value (some narrowing of its sets leaves
    /// one, `strict.rs`), whether a struct is in a struct set (`fits_struct`), and what is
    /// left of a value for Rust (`left.rs`, each field nobody narrows one value given later).
    /// Every field nobody narrows is then one member to choose, not the set (`reads_input`),
    /// and the fields worked out meanwhile are kept apart from their values (`memo_key`).
    pub choosing: u32,
    /// How many tests a field nobody narrows decides one way read as its set and another
    /// read as one value given later have been met (`depends_on_reading`, `memo_key`).
    pub mode_tests: u64,
    /// How many tests have been met that are decided one way lowered for Rust (a field nobody
    /// narrows is an input given later) and the same way in every other way to read (an
    /// expression read as a pattern, `as_pattern_expr`): a field worked out with such a test
    /// is kept apart for Rust only (`rust_prefix`).
    pub rust_tests: u64,
    /// The terms of the lists of events nobody narrows (`make_member`): inputs the event
    /// runtime narrows, whoever reads them (`reads_input`).
    pub input_terms: std::collections::HashSet<TermId>,
    /// How deep `twins.rs` is in structs given to structs.
    pub key_depth: u32,
    /// The event runtime's log, when this evaluator is kept for a run (`vol.rs`).
    pub vol: super::vol::Vol,
    /// What the event runtime gives a program running on events (`inputs.rs`).
    pub ins: Option<Box<super::inputs::Inputs>>,
}

/// A field being worked out, between `field_begin` and `field_end`.
pub struct FieldWork {
    sv: Rc<StructV>,
    /// (the field's name and its memo key, kept once)
    f: Sym,
    mk: MKey,
    keys: smallvec::SmallVec<[usize; 4]>,
    tests_before: u64,
    rust_before: u64,
    /// How many hits on busy fields there were when its work began (`busy_hits`).
    hits: usize,
    again: bool,
    mentions_itself: bool,
    fix_key: (Vec<usize>, String),
}

/// A read of a field of a struct left by the tail of a field's work (`Ev::tail_req`).
/// The literals a check of a struct is known by (`strict.rs`, `checking`).
pub type CheckKeys = smallvec::SmallVec<[usize; 4]>;

pub struct TailRead {
    sv: Rc<StructV>,
    f: Sym,
    /// Whether the read is written in the library.
    lib: bool,
}

/// `S: e` in the tail of a field whose `e` left a read to the field's work: `S` (the value of
/// the left), met with the read's value once it is worked out, as `refine` meets them.
struct TailSet {
    a: V,
    /// (the two sides as written, `refine_named`)
    left_q: Rc<str>,
    right_q: Rc<str>,
    span: Span,
}

/// Whether an expression is a set written only with names, literals, `_`, `never`, `|` and
/// `[S; _]` (`Ev::kept_set`).
pub(crate) fn set_form(e: &ast::Expr) -> bool {
    use ast::ExprKind as K;
    match &e.kind {
        K::Name(_) | K::Any | K::Never | K::Bool(_) | K::Text(_) | K::Regex(_) | K::Repeat { .. } => true,
        // (a number with a suffix is made by the maker the file it is written in sees)
        K::Number(n) => n.suffix.is_none(),
        K::Binary { op: ast::BinOp::Either, left, right, .. } => set_form(left) && set_form(right),
        _ => false,
    }
}

/// Whether a set may be kept and given again (`Ev::kept_set`): no term, nothing worked out a
/// member at a time, no struct.
fn keepable_set(v: &V) -> bool {
    match v {
        V::Never | V::Any | V::Ty(_) | V::Num(_) | V::Regex(_) => true,
        V::Val(x) => !matches!(x, Value::Map(_)),
        V::Cmp(_, x) => keepable_set(x),
        V::Union(xs) => xs.iter().all(keepable_set),
        _ => false,
    }
}

/// A set made only of sets written out (no value not known, no choice, nothing worked out a
/// member at a time): the same wherever it is made.
fn pure_set(v: &V) -> bool {
    match v {
        V::Never | V::Any | V::Val(_) | V::Ty(_) | V::Num(_) | V::Regex(_) | V::Struct(_) | V::Rec(_) => true,
        V::Cmp(_, x) => pure_set(x),
        V::ListSet(ls) => pure_set(&ls.source) && pure_set(&ls.member),
        V::Union(xs) | V::Inter(xs) => xs.iter().all(pure_set),
        V::List(l) => l.items.iter().all(pure_set) && l.tail.as_ref().is_none_or(pure_set),
        _ => false,
    }
}

/// Whether the field `f` of `sv` is said by exactly one statement, `f: …`, and nothing else:
/// no other piece, condition, rule or narrowing says anything of it. Its value is then what
/// that statement's expression gives, so a read in the expression's tail is its value.
fn one_statement_only(sv: &StructV, f: &str) -> bool {
    // (what the `:`s the struct was made by are checked for, `check_refine`, needs two
    // pieces that say something of the field: there is one)
    let mut n = 0;
    let fs = Sym::of(f);
    for p in &sv.pieces {
        match p {
            Piece::Lit { lit, skip, .. } => {
                if !lit.conds.is_empty() && lit.conds.iter().any(|c| c.condition_path().is_some_and(|(root, _)| root.name == f)) {
                    return false;
                }
                let about = lit.shape.about(fs);
                if about.is_empty() || (!skip.is_empty() && skip.contains(f)) {
                    continue;
                }
                // (each statement about `f` is `f: …`, or a pattern that makes it among others)
                for &i in about {
                    match &lit.stmts[i as usize].left {
                        ast::Left::Pattern(ast::Pattern { kind: ast::PatternKind::Name(_), .. }) => n += 1,
                        _ => return false,
                    }
                }
            }
            Piece::Given { name, .. } | Piece::Later { name, .. } | Piece::Provided { name, .. } if name == f => return false,
            Piece::Rule(_) => return false,
            _ => {}
        }
    }
    n == 1
}

/// The most work one request may take: compiling a program, or asking one value of it (the
/// REPL, the web page). No program can make the compiler run or grow without end: past
/// these, the work stops with the error `E-TOO-BIG` naming where it was, and every step
/// after that gives the same error, so that no part of the compiler that tries another way
/// on an error can carry on past it.
#[derive(Clone, Debug)]
pub struct Budget {
    /// Steps taken in this request (each expression worked out, each step deeper).
    pub steps: u64,
    /// The most steps one request may take.
    pub max_steps: u64,
    /// The most terms (values left for run time and the questions about them) the compiler
    /// may keep: they are what grows when work goes without end.
    pub max_terms: usize,
    /// The most struct values the compiler may keep alive at once.
    pub max_structs: usize,
    /// The most memory the process may hold, in megabytes, checked every few thousand steps
    /// (Linux: the resident size): work that grows past it stops with `E-TOO-BIG` instead of
    /// being killed by the system's memory limit. `GRAPH_MAX_MEMORY_MB` sets another.
    pub max_memory_mb: u64,
    /// The error, once the budget is spent.
    pub spent: Option<Error>,
    /// Whether this request was cancelled (`cancel.rs`): `spent` is then `E-CANCELLED`, and
    /// nothing worked out from then on is kept (`Ev::keeps`).
    pub cancelled: bool,
}

/// The default budget: far more than any program of the book or its case studies needs,
/// and small enough that a debug build stops in well under a minute and a few hundred
/// megabytes. `GRAPH_MAX_STEPS`, `GRAPH_MAX_TERMS` and `GRAPH_MAX_STRUCTS` set others.
pub const MAX_STEPS: u64 = 20_000_000;
pub const MAX_TERMS: usize = 4_000_000;
pub const MAX_STRUCTS: usize = 2_000_000;
/// Below the 3 GB cap every build and test runs under, so the guard trips first.
pub const MAX_MEMORY_MB: u64 = 2_500;

/// The process's resident memory in megabytes (Linux; 0 elsewhere, where the guard is off).
fn resident_mb() -> u64 {
    #[cfg(target_os = "linux")]
    {
        if let Ok(s) = std::fs::read_to_string("/proc/self/statm") {
            if let Some(pages) = s.split_whitespace().nth(1).and_then(|x| x.parse::<u64>().ok()) {
                return pages * 4096 / (1024 * 1024);
            }
        }
    }
    0
}

impl Default for Budget {
    fn default() -> Budget {
        let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok());
        Budget {
            steps: 0,
            max_steps: env("GRAPH_MAX_STEPS").unwrap_or(MAX_STEPS),
            max_terms: env("GRAPH_MAX_TERMS").map(|x| x as usize).unwrap_or(MAX_TERMS),
            max_structs: env("GRAPH_MAX_STRUCTS").map(|x| x as usize).unwrap_or(MAX_STRUCTS),
            max_memory_mb: env("GRAPH_MAX_MEMORY_MB").unwrap_or(MAX_MEMORY_MB),
            spent: None,
            cancelled: false,
        }
    }
}

impl Drop for Ev {
    /// The struct values hold each other through their memos, in cycles and in chains as
    /// long as a name that mentions itself was followed: emptied first, they are freed
    /// without going deep.
    fn drop(&mut self) {
        if std::env::var("GRAPH_BUDGET_REPORT").is_ok() {
            eprintln!("BUDGET steps={} terms={} structs={}", self.budget.steps, self.cx.terms.len(), self.made.recorded());
            if self.interp != super::interp::Interp::Off {
                let [uses, back, compared, differ] = self.interp_stats;
                eprintln!("INTERP uses={uses} given-back={back} compared={compared} differ={differ}");
            }
            // (the terms made, by their kind and, for a step, its operation)
            let mut by: BTreeMap<String, usize> = BTreeMap::new();
            for t in self.cx.terms.iter() {
                let d = format!("{t:?}");
                let k: String = match d.find('(') {
                    Some(i) if d.starts_with("Prim(") => d[..d[i + 1..].find([',', '(']).map_or(d.len(), |j| i + 1 + j)].to_string(),
                    Some(i) => d[..i].to_string(),
                    None => d,
                };
                *by.entry(k).or_default() += 1;
            }
            let mut v: Vec<_> = by.into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1));
            eprintln!("TERMS {}", v.iter().take(12).map(|(k, n)| format!("{k}={n}")).collect::<Vec<_>>().join(" "));
        }
        if std::env::var("GRAPH_ALIVE_REPORT").is_ok() {
            let alive = self.made.hold_alive();
            let mut by: HashMap<usize, (usize, usize)> = HashMap::default();
            for sv in &alive {
                let line = sv.pieces.iter().rev().find_map(|p| match p {
                    Piece::Lit { lit, .. } => Some(lit.line),
                    _ => None,
                });
                let e = by.entry(line.unwrap_or(0)).or_default();
                e.0 += 1;
                e.1 += sv.memo.borrow().len();
            }
            let mut v: Vec<_> = by.into_iter().collect();
            v.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
            let weight: usize = self.twins.keys().map(|k| k.weight()).sum();
            let kept = self.twins.values().filter(|h| matches!(h, super::twins::Held::Kept(..))).count();
            eprintln!("ALIVE structs={} twins={} (kept {kept}, key weight {weight}) terms={}", alive.len(), self.twins.len(), self.cx.terms.len());
            let mut wby: HashMap<usize, (usize, usize)> = HashMap::default();
            for (k, h) in self.twins.iter() {
                let line = h.get().and_then(|sv| {
                    sv.pieces.iter().rev().find_map(|p| match p {
                        Piece::Lit { lit, .. } => Some(lit.line),
                        _ => None,
                    })
                });
                let e = wby.entry(line.unwrap_or(0)).or_default();
                e.0 += 1;
                e.1 += k.weight();
            }
            let mut wv: Vec<_> = wby.into_iter().collect();
            wv.sort_by(|a, b| b.1 .1.cmp(&a.1 .1));
            for (line, (n, w)) in wv.into_iter().take(12) {
                eprintln!("  twins at line {line}: {n} keys, weight {w}");
            }
            eprintln!(
                "  sizes: V {} Slot {} StructV {} Piece {} EnvNode {} Error {} Term {}",
                std::mem::size_of::<V>(),
                std::mem::size_of::<Slot>(),
                std::mem::size_of::<StructV>(),
                std::mem::size_of::<Piece>(),
                std::mem::size_of::<EnvNode>(),
                std::mem::size_of::<Error>(),
                std::mem::size_of::<Term>()
            );
            for (line, (n, m)) in v.into_iter().take(25) {
                eprintln!("  {n:>8} structs, {m:>8} memo entries, literal at line {line}");
            }
        }
        // (every struct alive is held while the twins table lets go of its own: a chain of
        // structs each holding the one before, all kept there, is then freed newest first,
        // not each from inside the freeing of the next)
        // (the frames first: their slots can hold structs whose scopes hold the frame)
        let frames: Vec<Rc<super::interp::UseFrame>> = self.frames_made.0.drain(..).filter_map(|w| w.upgrade()).collect();
        for fr in &frames {
            fr.forget_all();
        }
        drop(frames);
        let alive = self.made.hold_alive();
        self.twins.clear();
        super::val::forget(alive);
        self.made.forget_memos();
    }
}

const MAX_DEPTH: u32 = 200_000;

/// How many scopes of braces `braces_scope` keeps.
const BRACES_SCOPES: usize = 64;

thread_local! {
    /// How many times each field (by the line of the literal that writes it) was worked out
    /// (`GRAPH_FIELD_PROFILE`): for finding what a run on events works out again.
    pub static FIELD_PROFILE: RefCell<HashMap<String, usize>> = RefCell::new(HashMap::default());
}

/// How deep the evaluator is before an `S: e` in the tail of a field is read in the loop of
/// tail steps (`tail_chain`, `TailSet`) rather than one level deeper as written. Both give the
/// same answer; the loop keeps a long chain at one depth (a count down of 100,000 written
/// `value: Nat: match …`), and the read one level deeper makes fewer checks after a short
/// one (parsing 10,000 chars of the prelude: 13.52 → 13.16 G instructions;
/// IMPLEMENTATION_LOG, "eval-cost-5").
const SET_TAIL_DEPTH: u32 = 256;

pub(crate) fn field_profile_on() -> bool {
    thread_local!(static ON: bool = std::env::var("GRAPH_FIELD_PROFILE").is_ok());
    ON.with(|b| *b)
}

/// The fields worked out most since the last time this was asked, and how often.
/// (`GRAPH_FIELD_PROFILE`) Counts `what` of the struct `sv`, by the line of its first literal.
pub(crate) fn profile_struct(what: &str, sv: &StructV) {
    if !field_profile_on() {
        return;
    }
    let line = sv.pieces.iter().find_map(|p| match p {
        Piece::Lit { lit, .. } => Some(lit.line),
        _ => None,
    });
    FIELD_PROFILE.with(|m| *m.borrow_mut().entry(format!("{what} {}", line.unwrap_or(0))).or_insert(0) += 1);
}

/// Whether a value a field kept may be given as it is to a copy of the struct
/// (`settled_fields`): one value, known, holding no term of the program as it runs.
pub(crate) fn settled_value(v: &V) -> bool {
    match v {
        V::Val(_) | V::Held(_) | V::Gen(..) => true,
        V::Struct(sv) => sv.inst.get().is_none(),
        V::List(l) => l.items.iter().all(settled_value) && l.tail.as_ref().is_none_or(settled_value),
        _ => false,
    }
}

/// A memo key (`memo_key`, `rust_prefix`) made on the stack, to look a field up with: a key
/// is a char below 8 and the field's name.
struct KeyBuf {
    buf: [u8; 32],
    long: String,
}

impl Default for KeyBuf {
    fn default() -> Self {
        KeyBuf { buf: [0; 32], long: String::new() }
    }
}

/// The entries of `Ev::key_cache`.
const KEY_CACHE: usize = 1024;

impl KeyBuf {
    fn key(&mut self, prefix: u8, f: &str) -> &str {
        let n = f.len() + 1;
        if n <= self.buf.len() {
            self.buf[0] = prefix;
            self.buf[1..n].copy_from_slice(f.as_bytes());
            // SAFETY: a char below 128 and a `str`'s bytes are UTF-8
            unsafe { std::str::from_utf8_unchecked(&self.buf[..n]) }
        } else {
            self.long.clear();
            self.long.push(prefix as char);
            self.long.push_str(f);
            &self.long
        }
    }
}

pub fn field_profile_take(n: usize) -> (usize, Vec<(String, usize)>) {
    FIELD_PROFILE.with(|m| {
        let mut v: Vec<(String, usize)> = m.borrow_mut().drain().collect();
        let total = v.iter().map(|x| x.1).sum();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        v.truncate(n);
        (total, v)
    })
}

impl Ev {
    pub fn new(program: &ast::Program) -> R<Ev> {
        let cx = Cx::new();
        let mut ev = Ev {
            cx,
            file: EnvNode::new_root(Frame::File),
            defs: vec![],
            by_name: HashMap::default(),
            scope_names: vec![HashMap::default()],
            scope_uses: vec![vec![]],
            scope_seen: vec![FastMap::default()],
            name_index: Default::default(),
            scope_modules: vec![None],
            scope_texts: vec![None],
            scope_places: HashMap::default(),
            file_places: Vec::new(),
            parts: program.parts.clone(),
            scope_includes: HashMap::default(),
            scope_envs: vec![],
            cond_scopes: vec![],
            lits: HashMap::default(),
            lit_free: RefCell::new(HashMap::default()),
            mentions: RefCell::new(FastMap::default()),
            mentions_mark: Cell::new(0),
            stmt_free: RefCell::new(HashMap::default()),
            expr_free: RefCell::new(HashMap::default()),
            quoted_memo: RefCell::new(HashMap::default()),
            rule_owners: FastMap::default(),
            owners: Default::default(),
            rules_beside: false,
            made_tags: std::collections::HashMap::new(),
            next_place: 0,
            lenient: 0,
            text_selves: None,
            view_selves: Vec::new(),
            walk_in_braces: false,
            rule_refusals: HashMap::default(),
            rule_sets_open: Vec::new(),
            list_folds: Vec::new(),
            list_field_frames: Vec::new(),
            rule_frames: Vec::new(),
            list_rule_reads: Vec::new(),
            list_field_memo: HashMap::default(),
            list_field_tpls: HashMap::default(),
            list_tails_found: HashMap::default(),
            list_reads_itself: HashMap::default(),
            list_op_sets: HashMap::default(),
            rule_sets_said: HashMap::default(),
            rule_saying: Vec::new(),
            rule_tpls: Vec::new(),
            rule_calls: HashMap::default(),
            residual: 0,
            residual_fors: Vec::new(),
            over_set: 0,
            declare: 0,
            active: vec![],
            in_kind: vec![],
            depth: 0,
            interp: super::interp::Interp::from_env(),
            interp_depth: 0,
            interp_level: 0,
            interp_no_twins: false,
            interp_lits: FastMap::default(),
            interp_joins: FastMap::default(),
            interp_stats: [0; 4],
            frames_on: std::env::var("GRAPH_FRAMES").map_or(true, |v| v != "0"),
            frame_layouts: FastMap::default(),
            frames_made: (Vec::new(), 0),
            arm_noted: FastSet::default(),
            itail: false,
            itail_req: None,
            depth_limit: MAX_DEPTH,
            match_bufs: Vec::new(),
            said_bufs: Vec::new(),
            key_cache: Box::new([const { None }; KEY_CACHE]),
            noted_cache: Box::new([const { (0, None) }; super::unused::NOTED_CACHE]),
            pat_memo: HashMap::default(),
            conds: vec![],
            warnings: vec![],
            silences: vec![],
            pass_givens: vec![],
            rule_uses: vec![],
            making_literal: 0,
            unused: Default::default(),
            unused_all: 0,
            rest_arms: HashMap::default(),
            arm_ranges: FastMap::default(),
            text_lits: FastMap::default(),
            walks_struct: HashMap::default(),
            slips_checked: FastSet::default(),
            copy_names_checked: std::collections::HashSet::new(),
            never_checked: std::collections::HashSet::new(),
            left_structs: std::collections::HashSet::new(),
            made_names: Vec::new(),
            assuming: Assuming::default(),
            working: vec![],
            busy_seen: 0,
            busy_names: Vec::new(),
            deferred_maps: HashMap::default(),
            range_walks: HashMap::default(),
            arm_scopes: 0,
            fixing: HashMap::default(),
            arm_known: Vec::new(),
            kept_binds: None,
            arm_lengths: Vec::new(),
            arm_memo: Vec::new(),
            fields_cache: FastMap::default(),
            no_group: Rc::new(Group::default()),
            n_user: 0,
            list_fits: HashMap::default(),
            lib_by_name: HashMap::default(),
            setting_fields: None,
            visible: Vec::new(),
            handler_key: None,
            event_arms: HashMap::default(),
            raw_watches: 0,
            event_arms_checked: std::collections::HashSet::new(),
            narrowed_names: None,
            recording: Vec::new(),
            float_defs: [None, None],
            float_writing: None,
            float_views: HashMap::default(),
            lib_env: EnvNode::new_root(Frame::Library),
            list_views: HashMap::default(),
            regex_cache: FastMap::default(),
            texts_as_written: false,
            same_sets: HashMap::default(),
            kept_sets: FastMap::default(),
            list_shape_keys: None,
            tail_here: false,
            may_tail: false,
            tail_req: None,
            tail_sets: Vec::new(),
            is_arms: HashMap::default(),
            self_tpls: HashMap::default(),
            record_defs: HashMap::default(),
            asking_names: Vec::new(),
            asking_own: Vec::new(),
            rules_on_provided: HashMap::default(),
            added_tables: None,
            no_rule_hit: false,
            expanding: Vec::new(),
            show_depth: 0,
            of_gens: FastMap::default(),
            full_lists: FastMap::default(),
            export_reads: None,
            strict_memo: HashMap::default(),
            disjoint_memo: HashMap::default(),
            assume_hits: 0,
            raw_top: false,
            concat_walks: HashMap::default(),
            braces_scopes: Vec::new(),
            open_memo: HashMap::default(),
            rests: HashMap::default(),
            arrays: HashMap::default(),
            alt_sets: HashMap::default(),
            top_reads: HashMap::default(),
            sym_names: HashMap::default(),
            field_cycles: 0,
            arm_reads: 0,
            busy_hits: Vec::new(),
            self_reads: Vec::new(),
            name_reads: Vec::new(),
            outer_depth: 0,
            fields_working: Vec::new(),
            outer_stack: Vec::new(),
            needs_itself: Vec::new(),
            expanding_sets: Vec::new(),
            call_texts: HashMap::default(),
            uses: None,
            externs: HashMap::default(),
            given: HashMap::default(),
            origins: Vec::new(),
            maybe: String::new(),
            checking: Vec::new(),
            checking_structs: Vec::new(),
            made: Made::default(),
            twins: Default::default(),
            twin_counts: Default::default(),
            arm_proofs: Default::default(),
            arm_proofs_at: 0,
            lit_ids: Default::default(),
            set_field_said: Default::default(),
            collect_at: super::collect::COLLECT_MIN,
            collect_nodes: 0,
            fixed_values: FastMap::default(),
            collect_young_from: 0,
            collect_minors: 0,
            choice_fits: None,
            alternatives_checked: false,
            writing_pattern: false,
            refining: 0,
            builtins: (None, None, None),
            refined_names: FastMap::default(),
            cache_marks: [0; 6],
            checking_rests: false,
            round: 0,
            listed_tested: false,
            listed_seen: Vec::new(),
            for_rust: false,
            choosing: 0,
            mode_tests: 0,
            rust_tests: 0,
            input_terms: std::collections::HashSet::new(),
            key_depth: 0,
            vol: Default::default(),
            ins: None,
            budget: Budget::default(),
            reached_never: None,
            why_none: Vec::new(),
            never_why: None,
            never_why_of: HashMap::default(),
            field_why: HashMap::default(),
            two_answers: HashMap::default(),
            literals: Default::default(),
            programs: Default::default(),
        };
        ev.scope_envs.push(ev.file.clone());
        ev.load_items(&program.items, 0)?;
        ev.settle_scopes();
        ev.n_user = ev.defs.len();
        ev.load_library()?;
        ev.settle_owners()?;
        Ok(ev)
    }

    /// The statements of a file, as definitions of its scope; an included file's statements
    /// in a scope of their own (section 3).
    fn load_items(&mut self, items: &[ast::Item], scope: usize) -> R<()> {
        // the names the file's statements write on their own
        let own: BTreeSet<String> = items
            .iter()
            .filter_map(|it| match it {
                ast::Item::Statement(s) => s.left.as_name().map(|n| n.name.to_string()),
                _ => None,
            })
            .collect();
        for item in items {
            match item {
                ast::Item::Statement(s) => {
                    self.scope_places.entry(scope).or_insert(s.span);
                    let mut s = s.clone();
                    if let ast::Left::Pattern(p) = &s.left {
                        s.left = ast::Left::Pattern(self.resolve_left(p, &own, &super::matching::Around::File)?);
                    }
                    let s = Rc::new(s);
                    match &s.left {
                        // a path that begins with a pattern gives a member to every value the
                        // pattern fits (`owners.rs`)
                        ast::Left::Condition(_) if s.owner_path().is_some() => {
                            let env = self.scope_envs[scope].clone();
                            self.owners.pending.push((s.clone(), env));
                        }
                        ast::Left::Condition(_) => {
                            self.conds.push(s.clone());
                            self.cond_scopes.push(scope);
                        }
                        ast::Left::Pattern(p) => {
                            if let ast::PatternKind::Name(n) = &p.kind {
                                self.add_source_in(&n.name, Source::Stmt(s.clone()), n.span, scope);
                            } else {
                                let mut seen = BTreeSet::new();
                                for n in p.names() {
                                    if seen.insert(n.name.to_string()) {
                                        self.add_source_in(
                                            &n.name,
                                            Source::Pat(s.clone()),
                                            n.span,
                                            scope,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                ast::Item::Scope(sc) => {
                    let k = sc.id;
                    self.scope_includes.entry(k).or_insert(sc.span);
                    while self.scope_modules.len() <= k {
                        self.scope_modules.push(None);
                    }
                    if sc.module.is_some() {
                        self.scope_modules[k] = sc.module.clone();
                    }
                    while self.scope_texts.len() <= k {
                        self.scope_texts.push(None);
                    }
                    if let Some(t) = &sc.text {
                        // a further file of `include [a, b]` is more of the same scope: its
                        // text after the first's
                        self.scope_texts[k] = Some(match &self.scope_texts[k] {
                            Some(first) => format!("{first}\n{t}").into(),
                            None => t.clone(),
                        });
                        let first = sc.items.iter().find_map(|i| match i {
                            ast::Item::Statement(s) => Some(s.span),
                            _ => None,
                        });
                        if let (Some(at), Some(m)) = (first, &sc.module) {
                            self.file_places.push((at, format!("the included file `{m}`")));
                        }
                    }
                    while self.scope_names.len() <= k {
                        let n = self.scope_names.len();
                        self.scope_names.push(HashMap::default());
                        self.scope_uses.push(vec![]);
                        self.scope_seen.push(FastMap::default()); self.name_index.borrow_mut().clear();
                        self.scope_envs.push(EnvNode::new_root(Frame::Scope(n)));
                    }
                    if !self.scope_uses[scope].contains(&k) {
                        self.scope_uses[scope].push(k);
                    }
                    self.load_items(&sc.items, k)?;
                }
                ast::Item::Include(i) => return unsupported(i.span, "`include` (section 12)"),
                ast::Item::ExternType(e) => {
                    return unsupported(e.span, "`extern` (sections 10 and 12)")
                }
                ast::Item::ExternRustFn(e) => return unsupported(e.span, "`extern` (section 12)"),
            }
        }
        Ok(())
    }

    /// What each included file is (`check_names`' `CHECKED`), by scope: its text, the names it
    /// makes, what it includes, and the files outside it whose statements narrow what it holds
    /// (htmx.graph's `added_attributes.hx_get: Str;` narrows html.graph's `added_attributes`,
    /// and so every definition of html.graph that reads it), each the same way. `None` for the
    /// program's own file, a file whose text is not known, and a file whose names the program's
    /// own file narrows. Two scopes with the same key mean the same names, holding the same.
    pub(crate) fn scope_keys(&self) -> Vec<Option<u64>> {
        use std::hash::{Hash, Hasher};
        // the files whose statements narrow what each file holds, written outside it: a path
        // at the top of a file from a name of this one (`html_attributes.hx_get: {};`), and a
        // path from a pattern (`(p: S).a: v`), which may give a member to any value
        let n = self.scope_names.len();
        let mut narrowed_from: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
        for (c, &s) in self.conds.iter().zip(&self.cond_scopes) {
            let Some((root, _)) = c.condition_path() else { continue };
            let Some(i) = self.def_seen(&root.name, s).filter(|&i| i < self.n_user) else { continue };
            let k = self.defs[i].scope;
            if k != s && k < n {
                narrowed_from[k].insert(s);
            }
        }
        let owner_scopes: BTreeSet<usize> = (self.owners.rules.iter().map(|r| &r.env))
            .chain(self.owners.pending.iter().map(|(_, env)| env))
            .filter_map(|env| self.scope_envs.iter().position(|e| Rc::ptr_eq(e, env)))
            .collect();
        for (k, from) in narrowed_from.iter_mut().enumerate() {
            from.extend(owner_scopes.iter().filter(|&&s| s != k));
        }
        fn put(ev: &Ev, k: usize, from: &[BTreeSet<usize>], h: &mut std::collections::hash_map::DefaultHasher, visiting: &mut Vec<usize>) -> Option<()> {
            if visiting.contains(&k) {
                return Some(());
            }
            visiting.push(k);
            ev.scope_texts.get(k)?.as_deref()?.hash(h);
            ev.scope_modules.get(k).hash(h);
            let mut names: Vec<&String> = ev.scope_names[k].keys().collect();
            names.sort();
            names.hash(h);
            ev.scope_uses[k].len().hash(h);
            for u in &ev.scope_uses[k] {
                put(ev, *u, from, h, visiting)?;
            }
            from[k].len().hash(h);
            for s in &from[k] {
                put(ev, *s, from, h, visiting)?;
            }
            Some(())
        }
        (0..n)
            .map(|k| {
                if k == 0 {
                    return None;
                }
                let mut h = std::collections::hash_map::DefaultHasher::new();
                put(self, k, &narrowed_from, &mut h, &mut Vec::new())?;
                Some(h.finish())
            })
            .collect()
    }

    /// The names each file sees: its own, then those of the files it includes (section 3:
    /// `include "file";` makes the file's names usable here; a statement here about one of
    /// them makes a new name, which hides the included one here). The program's own file sees
    /// them through `by_name`.
    fn settle_scopes(&mut self) {
        fn seen(
            k: usize,
            names: &[HashMap<String, usize>],
            uses: &[Vec<usize>],
            out: &mut HashMap<String, usize>,
            visiting: &mut Vec<usize>,
        ) {
            if visiting.contains(&k) {
                return;
            }
            visiting.push(k);
            for (n, i) in &names[k] {
                out.entry(n.clone()).or_insert(*i);
            }
            for u in &uses[k] {
                seen(*u, names, uses, out, visiting);
            }
        }
        for k in 1..self.scope_names.len() {
            let mut out = HashMap::default();
            seen(
                k,
                &self.scope_names,
                &self.scope_uses,
                &mut out,
                &mut vec![],
            );
            self.scope_seen[k] = out; self.name_index.borrow_mut().clear();
        }
        let mut main = HashMap::default();
        for u in self.scope_uses[0].clone() {
            seen(
                u,
                &self.scope_names,
                &self.scope_uses,
                &mut main,
                &mut vec![],
            );
        }
        for (n, i) in main {
            self.by_name.entry(n).or_insert(i); self.name_index.borrow_mut().clear();
        }
    }

    /// Reads the library's statements (`prelude.graph`). A name the program defines hides
    /// the library's name of the same spelling (section 3: a name made in a scope hides one
    /// outside it).
    fn load_library(&mut self) -> R<()> {
        let lib =
            super::library::library_program().map_err(|e| {
                Error::new(
                    e.code,
                    proc_macro2::Span::call_site(),
                    format!("in the library: {}", e.message),
                )
            })?;
        for item in &lib.items {
            // `include "main.graph" as main;` (book, "The prelude"): the program being
            // compiled is the file `main.graph`, and `main` is its statements as one struct,
            // as `include … as` makes one: `main: { a: ^a, b: ^b, … }` for its names `a`,
            // `b`, …, read where its statements are, so each field is the program's own value
            // (nothing is worked out twice)
            if let ast::Item::Include(inc) = item {
                if let (Some(as_name), "main.graph") = (&inc.as_name, inc.file.as_str()) {
                    self.load_main(&as_name.name)?;
                }
                continue;
            }
            if let ast::Item::Statement(s) = item {
                // a path that begins with a pattern gives a member to every value the pattern
                // fits (`owners.rs`)
                if s.owner_path().is_some() {
                    let env = self.lib_env.clone();
                    self.owners.pending.push((Rc::new(s.clone()), env));
                    continue;
                }
                if let Some(n) = s.left.as_name() {
                    let s = Rc::new(s.clone());
                    let i = match self.lib_by_name.get(n.name.as_str()) {
                        Some(i) => *i,
                        None => {
                            let i = self.defs.len();
                            self.defs.push(Rc::new(NameDef {
                                name: n.name.to_string(),
                                sources: vec![],
                                state: RefCell::new(DefState::Todo),
                                used: Cell::new(false),
                                lib: true,
                                in_program: false,
                                span: Span::call_site(),
                                scope: 0,
                            }));
                            self.lib_by_name.insert(n.name.to_string(), i); self.name_index.borrow_mut().clear();
                            // the program sees it unless it defines the name itself
                            self.by_name.entry(n.name.to_string()).or_insert(i); self.name_index.borrow_mut().clear();
                            i
                        }
                    };
                    Rc::get_mut(&mut self.defs[i])
                        .expect("definitions are built before use")
                        .sources
                        .push(Source::Stmt(s));
                }
            }
        }
        Ok(())
    }

    /// The library's name for the program (`include ["main.graph", "tuning.graph"] as name;`):
    /// a struct of a field for each name of the program (those its own file and its parts
    /// define, and those of the files it includes), each the program's value of it.
    fn load_main(&mut self, name: &str) -> R<()> {
        // the names the program's own file writes, and those it sees from the files it
        // includes (`include "app.graph";` makes them names of the program)
        let mut names: Vec<String> = self
            .by_name
            .iter()
            .filter(|(_, i)| **i < self.n_user && !self.defs[**i].lib)
            .map(|(n, _)| n.clone())
            .collect();
        names.sort();
        names.dedup();
        // (each `n: ^n`, made as a tree: a name no text writes bare, `for` or `"data-row"`, is
        // a field all the same)
        let text = format!("{name}: {{}};");
        let parsed = ast::parse_program_str(&text).map_err(|e| {
            Error::new(e.code, Span::call_site(), format!("in the library's `main`: {}", e.message))
        })?;
        let Some(ast::Item::Statement(mut s)) = parsed.items.into_iter().next() else {
            return Ok(());
        };
        let sp = Span::call_site();
        let entries: Vec<ast::Entry> = names
            .iter()
            .map(|n| {
                let name = ast::Name { name: graph_syntax::book::Sym::from(n.clone()), span: sp };
                ast::Entry::statement(ast::Statement {
                    left: ast::Left::Pattern(ast::Pattern { kind: ast::PatternKind::Name(name.clone()), span: sp }),
                    right: ast::Expr { kind: ast::ExprKind::Outer { name, up: 1 }, span: sp },
                    span: sp,
                    doc: None,
                })
            })
            .collect();
        s.right.kind = ast::ExprKind::Struct { entries };
        let i = self.defs.len();
        let s = Rc::new(s);
        self.defs.push(Rc::new(NameDef {
            name: name.to_string(),
            sources: vec![Source::Stmt(s)],
            state: RefCell::new(DefState::Todo),
            used: Cell::new(false),
            lib: true,
            in_program: true,
            span: Span::call_site(),
            scope: 0,
        }));
        self.lib_by_name.insert(name.to_string(), i); self.name_index.borrow_mut().clear();
        self.by_name.entry(name.to_string()).or_insert(i); self.name_index.borrow_mut().clear();
        Ok(())
    }

    fn add_source_in(&mut self, name: &str, s: Source, span: Span, scope: usize) {
        let table = if scope == 0 {
            &self.by_name
        } else {
            &self.scope_names[scope]
        };
        let i = match table.get(name) {
            Some(i) => *i,
            None => {
                let i = self.defs.len();
                self.defs.push(Rc::new(NameDef {
                    name: name.to_string(),
                    sources: vec![],
                    state: RefCell::new(DefState::Todo),
                    used: Cell::new(false),
                    lib: false,
                    in_program: false,
                    span,
                    scope,
                }));
                if scope == 0 {
                    self.by_name.insert(name.to_string(), i); self.name_index.borrow_mut().clear();
                } else {
                    self.scope_names[scope].insert(name.to_string(), i);
                }
                i
            }
        };
        Rc::get_mut(&mut self.defs[i])
            .expect("definitions are built before use")
            .sources
            .push(s);
    }

    pub fn save(&mut self) -> Ctx {
        Ctx {
            lenient: std::mem::take(&mut self.lenient),
            residual: std::mem::take(&mut self.residual),
            over_set: std::mem::take(&mut self.over_set),
            declare: std::mem::take(&mut self.declare),
            active: std::mem::take(&mut self.active),
        }
    }
    pub fn restore(&mut self, c: Ctx) {
        self.lenient = c.lenient;
        self.residual = c.residual;
        self.over_set = c.over_set;
        self.declare = c.declare;
        self.active = c.active;
    }

    /// `f`, one step deeper: on a stack that grows as needed, and with a clean error when the
    /// work goes deeper than any program needs (something that mentions itself without
    /// end), so that no program crashes the compiler.
    pub fn deep<T>(&mut self, span: Span, f: impl FnOnce(&mut Ev) -> R<T>) -> R<T> {
        self.enter(span)?;
        let r = stacker::maybe_grow(64 * 1024, 4 * 1024 * 1024, || f(self));
        self.leave();
        r
    }

    pub(crate) fn enter(&mut self, span: Span) -> R<()> {
        self.spend(span)?;
        self.depth += 1;
        if self.depth > MAX_DEPTH.min(self.depth_limit) {
            self.depth = 0;
            return err("E-DEPTH", span, "the compiler could not see this end: working it out goes too deep (section 8: a struct that combines with itself has a value only if the combining ends)");
        }
        Ok(())
    }
    /// One step of work, within the request's budget (`Budget`), for work that is not a
    /// step deeper (the automata of `auto.rs`).
    pub(crate) fn spend_step(&mut self, span: Span) -> R<()> {
        self.spend(span)
    }

    /// One step of work, within the request's budget (`Budget`).
    fn spend(&mut self, span: Span) -> R<()> {
        if let Some(e) = &self.budget.spent {
            return Err(e.clone());
        }
        // a newer event or edit cancels the request (`cancel.rs`): every step after is the error
        if super::cancel::step() {
            let e = super::cancel::cancelled_error(span);
            self.budget.spent = Some(e.clone());
            self.budget.cancelled = true;
            return Err(e);
        }
        self.budget.steps += 1;
        self.maybe_collect();
        let terms = self.cx.terms.len();
        // the structs alive are counted only when the record of those made grows past the
        // limit: the record is then cut to those still alive
        let structs = if self.made.recorded() > self.budget.max_structs {
            self.made.alive()
        } else {
            0
        };
        // the process's memory, looked at every 16 384 steps (reading it costs a system call)
        let memory_mb = if self.budget.steps % 16_384 == 0 { resident_mb() } else { 0 };
        if self.budget.steps > self.budget.max_steps
            || terms > self.budget.max_terms
            || structs > self.budget.max_structs
            || memory_mb > self.budget.max_memory_mb
        {
            let what = if memory_mb > self.budget.max_memory_mb {
                format!("it used more than {} MB of memory", self.budget.max_memory_mb)
            } else if terms > self.budget.max_terms {
                format!("it made more than {} terms", self.budget.max_terms)
            } else if structs > self.budget.max_structs {
                format!("it kept more than {} structs", self.budget.max_structs)
            } else {
                format!("it took more than {} steps", self.budget.max_steps)
            };
            let e = Error::new(
                "E-TOO-BIG",
                span,
                format!("working this out is too big for the compiler: {what} (something here is worked out again and again, or grows without end; `GRAPH_MAX_STEPS`, `GRAPH_MAX_TERMS`, `GRAPH_MAX_STRUCTS` and `GRAPH_MAX_MEMORY_MB` give a larger budget)"),
            );
            // what was worked out most, when asked (`GRAPH_FIELD_PROFILE`): where it went
            if let Ok(v) = std::env::var("GRAPH_FIELD_PROFILE") {
                // (a number says how many lines to print)
                let (total, top) = field_profile_take(v.parse().unwrap_or(24));
                eprintln!("budget spent; fields worked out: {total}");
                for (k, n) in top {
                    eprintln!("  {n:>9} {k}");
                }
            }
            self.budget.spent = Some(e.clone());
            return Err(e);
        }
        Ok(())
    }

    /// Starts a new request with the whole budget (`Budget`).
    pub fn new_request(&mut self) {
        if std::env::var("GRAPH_BUDGET_REPORT").is_ok() {
            eprintln!("BUDGET steps={} terms={} structs={}", self.budget.steps, self.cx.terms.len(), self.made.recorded());
        }
        self.budget.steps = 0;
        self.budget.spent = None;
        self.budget.cancelled = false;
    }

    /// Whether what is worked out now may be kept (in a memo, a name's value, a cache): not
    /// once the request is cancelled (`cancel.rs`), since a part of the compiler that caught
    /// the error may have tried another way and found something else.
    #[inline]
    pub(crate) fn keeps(&self) -> bool {
        !self.budget.cancelled
    }

    /// The budget's error, if this request spent it: given instead of whatever the request
    /// gave, since a part of the compiler that tried another way may have hidden it.
    pub fn budget_error(&self) -> Option<Error> {
        self.budget.spent.clone()
    }

    pub(crate) fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    // ------------------------------------------------------------------ names of the file

    /// The value of the i-th name of the file. While it is being worked out, a use of it is a
    /// set that mentions itself, kept as `Lazy`.
    pub fn name_value(&mut self, i: usize) -> R<V> {
        let def = self.defs[i].clone();
        self.vol_read_name(i);
        match &*def.state.borrow() {
            DefState::Done(v) => return Ok(v.clone()),
            DefState::Busy => {
                self.busy_seen += 1;
                self.busy_names.push(i);
                return Ok(V::Lazy(i));
            }
            DefState::Todo => {}
        }
        *def.state.borrow_mut() = DefState::Busy;
        let saved = self.save();
        let outer_why = self.never_why.take();
        let needs_before = self.needs_itself.len();
        let names_before = self.busy_names.len();
        // (a name has one value, kept for every way to read it: the tests its work met that a
        // way to read decides are its own, not those of the field that happened to read it
        // first, which would otherwise be kept for that way to read alone, `mode_tests`)
        let (tests_before, rust_before) = (self.mode_tests, self.rust_tests);
        let r = self.compute_def(&def);
        self.mode_tests = tests_before;
        self.rust_tests = rust_before;
        for x in &mut self.needs_itself[needs_before..] {
            x.2.get_or_insert(i);
        }
        // a read of this name, or of a name worked out inside its work (`Within` reading itself
        // in its own `both`), while it was being worked out was answered now that the work is
        // done: what reads the name from outside did not read anything being worked out (a
        // walk of a list whose members first meet `Int32` is not left waiting, `forc.rs`)
        let mut read = self.busy_names.split_off(names_before);
        let all = read.len();
        read.retain(|&j| j != i && matches!(*self.defs[j].state.borrow(), DefState::Busy));
        self.busy_seen -= (all - read.len()) as u64;
        self.busy_names.extend(read);
        let why = std::mem::replace(&mut self.never_why, outer_why);
        self.restore(saved);
        match r {
            Ok(v) => {
                if let (V::Never, Some(why)) = (&v, why) {
                    self.never_why_of.insert(i, why);
                }
                // a name that is only another name that is only it again (`a: b; b: a`)
                // says nothing about any value: nothing is worked out from itself
                let v = match v {
                    V::Lazy(j) if j == i || self.lazy_cycle(j, i) => V::Never,
                    other => other,
                };
                // a statement's struct is at the statement (book, "Identity")
                // a topic: what the runtime gives it (`inputs.rs`)
                let v = match self.topic_value(i, &v) {
                    Ok(Some(t)) => t,
                    Ok(None) => v,
                    Err(e) => {
                        *def.state.borrow_mut() = DefState::Todo;
                        return Err(e);
                    }
                };
                let name = def.name.to_string();
                self.place_at(&v, || name);
                // (a request cancelled keeps nothing it found after: `cancel.rs`)
                *def.state.borrow_mut() = if self.keeps() { DefState::Done(v.clone()) } else { DefState::Todo };
                Ok(v)
            }
            Err(e) => {
                *def.state.borrow_mut() = DefState::Todo;
                Err(e)
            }
        }
    }

    pub(super) fn compute_def(&mut self, def: &NameDef) -> R<V> {
        // a struct of the library whose store is one of Rust's floats (`F64.build.rust: "f64";`) is
        // kept as that float, its fields read from what is written (`floats.rs`)
        if def.lib && self.float_writing.as_deref() != Some(def.name.as_str()) {
            if let Some(k) = super::floats::float_store(&def.name) {
                return Ok(V::Ty(Rc::new(k.desc())));
            }
        }
        let group = Rc::new(Group::default());
        let mut acc = V::Any;
        // the library's statements are seen from the library's own scope
        let file = if def.lib && !def.in_program {
            self.lib_env.clone()
        } else {
            self.scope_envs[def.scope].clone()
        };
        for s in &def.sources {
            let v = match s {
                // `metres: id;` makes a value known by the name it is given; an id of the
                // library is kept apart from the places of the program's own text
                // (`opfields.rs`, `lib_tag_value`)
                Source::Stmt(st) if st.tag_name().is_some() && def.lib => {
                    V::Val(self.lib_tag_value(&def.name))
                }
                Source::Stmt(st) if st.tag_name().is_some() => {
                    V::Val(self.tag_value(st.right.span, &def.name))
                }
                Source::Stmt(st) => self.eval_def(&st.right, &file, &group)?,
                Source::Pat(st) => self.pattern_piece(st, &def.name, &file, true)?,
            };
            // why the name is empty, for its error (`check_names`): one statement that is
            // empty by itself, or statements that each have a value and none together
            let (had, this) = (!acc.is_never(), !v.is_never());
            let given = if matches!(s, Source::Pat(_)) { Some(v.clone()) } else { None };
            acc = self.meet(acc, v, def_span(s))?;
            if acc.is_never() && self.never_why.is_none() && !def.lib {
                if let (Source::Pat(st), Some(given)) = (s, &given) {
                    self.never_why = Some(self.pattern_why(st, given, this, &def.sources, &file));
                }
                if let Source::Stmt(st) = s {
                    if !this {
                        self.never_why = self.why_empty(&st.right, &file);
                    } else if had {
                        // the statements so far, this one last, each with its value
                        let mut parts = Vec::new();
                        for o in &def.sources {
                            if let Source::Stmt(o) = o {
                                let v = self.quiet_value(&o.right, &file);
                                parts.push((o.clone(), v));
                            }
                            if std::ptr::eq(o, s) {
                                break;
                            }
                        }
                        if parts.len() >= 2 {
                            let _ = st;
                            self.never_why = Some(self.disagreeing_text(&parts));
                        }
                    }
                }
            }
        }
        // a condition at the top of a file that reads a path from this name narrows it, as
        // one in braces narrows a field (book, "Conditions"), wherever the name is written:
        // the name the path starts at is found as any name is, from the file the condition
        // is written in, so `operators.mul: { … }` in a library is one more piece of the
        // prelude's `operators` (OPEN_QUESTIONS 139, option C). What the condition says is
        // read in its own file. One that cannot narrow is still checked where it is written
        // (`check_names`). One through a field the postlude names (`App.build.memoize:
        // Memoized;`) says how the name is made, not what its values are: it is read as the
        // name's setting (`settings.rs`), and narrows nothing.
        if !self.conds.is_empty() {
            let me = self.defs.iter().position(|d| std::ptr::eq(&**d, def));
            for ci in 0..self.conds.len() {
                let c = self.conds[ci].clone();
                let Some((root, fields)) = c.condition_path() else { continue };
                if root.name != def.name {
                    continue;
                }
                let scope = self.cond_scopes[ci];
                if me.is_none() || self.def_seen(&root.name, scope) != me || self.setting_said(ci).is_some() {
                    continue;
                }
                let at = self.scope_envs[scope].clone();
                let x = self.eval(&c.right, &at)?;
                // a name of the library is narrowed by one more piece, met where its field
                // is read: working its fields out here would read the library's own names
                // (the operator tables) while this one is being worked out
                if def.lib {
                    let mut given = x;
                    for g in fields.iter().rev() {
                        given = V::Struct(StructV::new(
                            vec![Piece::Given { name: graph_syntax::book::Sym::new(&g.name), val: given }],
                            None,
                            &self.made,
                        ));
                    }
                    acc = self.meet(acc, given, c.span)?;
                    continue;
                }
                if let Some(n) = self.narrow_by_path(acc.clone(), &c, &fields, x)? {
                    acc = n;
                }
            }
        }
        // the library's provided part: the members of its rules at a key (`format[{ text, with
        // }]`), worked out as the provided field was
        if def.lib {
            if let (Some(op), V::Struct(sv)) = (super::library::provided_rule(&def.name), &acc) {
                for p in sv.pieces.iter() {
                    if let Piece::Rule(r) = p {
                        r.provided.set(Some(op));
                    }
                }
            }
        }
        // the library's provided part: fields worked out from the others (section 10)
        if def.lib {
            let pf = super::library::provided_fields(&def.name);
            if let (false, V::Struct(sv)) = (pf.is_empty(), &acc) {
                let mut pieces = sv.pieces.clone();
                for (name, op) in pf {
                    pieces.push(Piece::Provided {
                        name: graph_syntax::book::Sym::new(&name),
                        op: *op,
                    });
                }
                acc = V::Struct(StructV::new(pieces, None, &self.made));
            }
        }
        Ok(acc)
    }

    /// Why the set an expression writes is empty, when it is and the expression shows why:
    /// two sides of `:` that each have a value and share none, or a division by zero. The
    /// expression is worked out again piece by piece, without failing, to find the piece.
    pub fn why_empty(&mut self, e: &ast::Expr, env: &Env) -> Option<String> {
        use ast::BinOp as B;
        let ast::ExprKind::Binary { op, left, right, .. } = &e.kind else {
            return None;
        };
        let saved = self.lenient;
        self.lenient += 1;
        let a = self.eval(left, env);
        let b = self.eval(right, env);
        self.lenient = saved;
        let (Ok(a), Ok(b)) = (a, b) else { return None };
        match op {
            B::Both if a.is_never() => self.why_empty(left, env),
            B::Both if b.is_never() => self.why_empty(right, env),
            B::Both => Some(self.nothing_in_common(left, right, &a, &b, env)),
            B::Add | B::Sub | B::Mul | B::Div | B::Rem if a.is_never() => self.why_empty(left, env),
            B::Add | B::Sub | B::Mul | B::Div | B::Rem if b.is_never() => self.why_empty(right, env),
            B::Div | B::Rem => match &b {
                V::Val(Value::Num(r)) if num_traits::Zero::is_zero(&**r) => Some(format!(
                    "{} divides by zero, and that has no value (section 2)",
                    quoted(e)
                )),
                _ => None,
            },
            _ => None,
        }
    }

    /// The value of a name of the file as another statement sees it: "a name defined outside
    /// every struct means its whole set". A value not known becomes the set it is in, and a
    /// struct is a new value of the same definition.
    pub fn top_ref(&mut self, v: V) -> V {
        match v {
            V::Res(_, s) => (*s).clone(),
            V::Choice(_, a, b) => {
                let a = self.top_ref((*a).clone());
                let b = self.top_ref((*b).clone());
                V::union(vec![a, b])
            }
            V::Guarded(_, x) => self.top_ref((*x).clone()),
            V::Struct(sv) => V::Struct(sv.fresh(&self.made)),
            V::List(l) => {
                let items = l.items.iter().map(|x| self.top_ref(x.clone())).collect();
                let tail = l.tail.clone().map(|t| self.top_ref(t));
                V::List(Rc::new(ListV { items, tail, known: Default::default() }))
            }
            other => other,
        }
    }

    /// The set the members of a list a walk makes are in, from what the walk's step gave for
    /// a member not known (`v`, worked out inside the step, whose terms are the step's own):
    /// a value not known is the set it is in, and a struct is a value of the same definition
    /// whose fields worked out in the step are given as the sets their values were in there.
    /// So a member seen again reads each of those fields from itself, in what the step knew of
    /// it (`deleted: false` where the walk kept only members whose `deleted` was `false`), not
    /// worked out again from the step's own member, whose terms mean nothing outside the step.
    pub fn walk_member_set(&mut self, v: V) -> V {
        match v {
            V::Res(_, s) => (*s).clone(),
            V::Choice(_, a, b) => {
                let a = self.walk_member_set((*a).clone());
                let b = self.walk_member_set((*b).clone());
                V::union(vec![a, b])
            }
            V::Guarded(_, x) => self.walk_member_set((*x).clone()),
            V::List(l) => {
                let items = l.items.iter().map(|x| self.walk_member_set(x.clone())).collect();
                let tail = l.tail.clone().map(|t| self.walk_member_set(t));
                V::List(Rc::new(ListV { items, tail, known: Default::default() }))
            }
            V::Struct(sv) => {
                // the fields worked out in the step, each the set its value was in
                let mut given: Vec<(String, V)> = Vec::new();
                for f in sv.fields() {
                    let slot = {
                        let memo = sv.memo.borrow();
                        match memo.get(self.memo_key(&f).as_str()).or_else(|| memo.get(f.as_str())) {
                            Some(Slot::Done(x)) if x.is_value() => Some(x.clone()),
                            _ => None,
                        }
                    };
                    if let Some(x) = slot {
                        given.push((f, x));
                    }
                }
                if given.is_empty() {
                    return V::Struct(sv.fresh(&self.made));
                }
                let names: BTreeSet<String> = given.iter().map(|(f, _)| f.clone()).collect();
                let mut pieces = Vec::new();
                for (f, x) in given {
                    let val = self.walk_member_set(x);
                    pieces.push(Piece::Given { name: graph_syntax::book::Sym::from(f), val });
                }
                for p in &sv.pieces {
                    pieces.push(match p {
                        Piece::Lit { lit, skip, env, group, copied } => {
                            let mut skip2: BTreeSet<String> = (**skip).clone();
                            skip2.extend(lit.written.iter().filter(|w| names.contains(*w)).cloned());
                            Piece::Lit { lit: lit.clone(), skip: Rc::new(skip2), env: env.clone(), group: group.clone(), copied: *copied }
                        }
                        Piece::Given { name, .. } | Piece::Later { name, .. } | Piece::Provided { name, .. } if names.contains(name.as_str()) => continue,
                        other => other.clone(),
                    });
                }
                let made = StructV::new(pieces, None, &self.made);
                *made.place.borrow_mut() = sv.place.borrow().clone();
                V::Struct(made)
            }
            other => other,
        }
    }

    pub fn resolve_lazy(&mut self, i: usize) -> R<Option<V>> {
        let mut seen = vec![i];
        let mut cur = i;
        loop {
            let def = self.defs[cur].clone();
            let st = def.state.borrow();
            match &*st {
                DefState::Done(V::Lazy(j)) => {
                    if seen.contains(j) {
                        return Ok(Some(V::Never));
                    }
                    seen.push(*j);
                    cur = *j;
                }
                DefState::Done(v) => return Ok(Some(v.clone())),
                _ => return Ok(None),
            }
        }
    }

    /// Whether the name `j` is, through names that are only other names, the name `i`.
    fn lazy_cycle(&self, j: usize, i: usize) -> bool {
        let mut seen = vec![j];
        let mut cur = j;
        loop {
            let st = self.defs[cur].state.borrow();
            match &*st {
                DefState::Done(V::Lazy(k)) => {
                    if *k == i || seen.contains(k) {
                        return true;
                    }
                    seen.push(*k);
                    cur = *k;
                }
                _ => return false,
            }
        }
    }

    /// The id made by a bare `id` at this place (`Name: id;` or inside a statement): one
    /// per place it is written, so on a definition it is a kind, shared by every value of it.
    pub fn tag_value(&mut self, span: Span, name: &str) -> Value {
        self.tag_value_in(span, name, false)
    }

    /// `tag_value`, for an `id` written in the library (`lib`) or in a program's own text:
    /// the two are kept apart, as a place in the library's text and one at the same line and
    /// column of a program's are different places.
    pub fn tag_value_in(&mut self, span: Span, name: &str, lib: bool) -> Value {
        let s = span.start();
        let line = if lib { usize::MAX / 2 + s.line } else { s.line };
        // The place is the position; the name is part of the key as well, since the
        // statements of an included file read from text inside `graph!` all carry the
        // position of the macro (see `include.rs`).
        let named = name
            .bytes()
            .fold(0usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize));
        let key = (line, s.column ^ named.wrapping_shl(20), None);
        if let Some(v) = self.made_tags.get(&key) {
            return v.clone();
        }
        let t = self.cx.new_tag(name, false, false, true, span);
        let v = Value::Tag(t, None);
        self.made_tags.insert(key, v.clone());
        v
    }

    /// The id made by `id[k]` written at `span` with key `key` (book, "Identity"): one per
    /// place it is written, key, and place of the struct it is made in, so that two lists
    /// made by one definition (`shopping: Todos: { id }`, `chores: Todos: { id }`) have
    /// different rows, and a copy (`{ ..m, … }`), which keeps its place, keeps them.
    pub fn keyed_id(
        &mut self,
        span: Span,
        shown: Option<&str>,
        field: Option<&str>,
        key: Value,
        env: &Env,
    ) -> Value {
        let anchor = self.id_anchor(env);
        let s = span.start();
        let name = shown.unwrap_or("id");
        let named = name
            .bytes()
            .fold(0usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize));
        let k = (
            s.line,
            s.column ^ named.wrapping_shl(20),
            Some((key.clone(), anchor.as_ref().map_or(0, |p| p.key))),
        );
        if let Some(v) = self.made_tags.get(&k) {
            return v.clone();
        }
        let keyed = super::show::fmt_value(&key);
        let shown = match (&anchor, field) {
            (Some(p), Some(f)) => format!("{} → {f} → {keyed}", p.name),
            (Some(p), None) => format!("{} → {keyed}", p.name),
            (None, _) => format!("{name} → {keyed}"),
        };
        let t = self.cx.new_tag(&shown, false, false, true, span);
        let v = Value::Tag(t, None);
        self.made_tags.insert(k, v.clone());
        v
    }

    /// A struct whose own `id` is `id[k]` (`Row: { id: id[n], … }`, made in a `for`) is at the
    /// place that id names (`todos → rows → 3`; book, "Identity": an id is a path), so the
    /// things inside it are at its fields (`todos → rows → 3 → done_box`), as a statement's
    /// are at its own (`id_at_place`). `t` is the id, worked out as the struct's `id` (the
    /// field being worked out now).
    fn place_by_id(&mut self, t: &Value, env: &Env) {
        let Value::Tag(d, None) = t else { return };
        let mut at = Some(env.clone());
        let mut this = None;
        while let Some(e) = at {
            if let Frame::Struct { this: sv, .. } = &e.frame {
                this = Some(sv.clone());
                break;
            }
            if let Frame::Slots { fr, .. } = &e.frame {
                this = Some(self.frame_struct(fr));
                break;
            }
            at = e.parent.clone();
        }
        let Some(sv) = this else { return };
        let own = self.fields_working.last().is_some_and(|(p, f)| *p == Rc::as_ptr(&sv) && &**f == "id");
        if !own || sv.place.borrow().as_ref().is_some_and(|p| p.named()) {
            return;
        }
        let p = self.new_place(d.name.to_string());
        *sv.place.borrow_mut() = Some(p);
    }

    /// The id an `id` written at `span` in the braces of a field is (book, "Identity", "A thing
    /// inside a thing"): one per place of the struct it is written in, shown by that place's
    /// path (`counter → plus`), so each value of a definition has its own. `None` where the
    /// struct has no place named by a path yet.
    fn id_at_place(&mut self, span: Span, env: &Env) -> Option<Value> {
        let mut at = Some(env.clone());
        let mut this = None;
        while let Some(e) = at {
            if let Frame::Struct { this: sv, .. } = &e.frame {
                this = Some(sv.clone());
                break;
            }
            if let Frame::Slots { fr, .. } = &e.frame {
                this = Some(self.frame_struct(fr));
                break;
            }
            at = e.parent.clone();
        }
        let place = this?.place.borrow().clone().filter(|p| p.named())?;
        let s = span.start();
        let k = (s.line, s.column, Some((Value::kw("at a place"), place.key)));
        if let Some(v) = self.made_tags.get(&k) {
            return Some(v.clone());
        }
        let t = self.cx.new_tag(&place.name, false, false, true, span);
        let v = Value::Tag(t, None);
        self.made_tags.insert(k, v.clone());
        Some(v)
    }

    /// The place an `id[k]` is made in (book, "Identity"): the struct whose braces the `for`
    /// (or `match` arm) that gives `k` is written in. Seen from the `id[k]`, the frames are
    /// the struct being made for the member (`Row: { id: id[n] }`), the names the `for`
    /// gives, then the braces it is written in, outermost of those around it with no other
    /// names between (`Todos: { inner: { rows: … } }` is `Todos`'s). With no `for` or arm
    /// around it, the braces it is written in, outermost likewise. `None` at the top of a
    /// file: the statement is the place.
    pub fn id_anchor(&mut self, env: &Env) -> Option<Rc<Place>> {
        let mut frames = Vec::new();
        let mut at = Some(env.clone());
        while let Some(e) = at {
            frames.push(e.clone());
            at = e.parent.clone();
        }
        let is_local = |f: &Frame| matches!(f, Frame::Local(_) | Frame::Member { .. } | Frame::Narrowed(_));
        let start = match frames.iter().position(|e| is_local(&e.frame)) {
            Some(i) => frames[i..]
                .iter()
                .position(|e| !is_local(&e.frame))
                .map_or(frames.len(), |j| i + j),
            None => 0,
        };
        let mut found = None;
        for e in &frames[start..] {
            match &e.frame {
                Frame::Struct { this, .. } => found = Some(this.clone()),
                Frame::Slots { fr, .. } => found = Some(self.frame_struct(fr)),
                Frame::Refined(_) => {}
                _ => break,
            }
        }
        found.map(|sv| self.place_of(&sv))
    }

    /// The place of a struct value, given one of its own when it has none yet (a member of a
    /// list): such a place is told apart from every other, and shown `_`.
    pub fn place_of(&mut self, sv: &Rc<StructV>) -> Rc<Place> {
        if let Some(p) = sv.place.borrow().as_ref() {
            return p.clone();
        }
        let p = self.new_place("_".to_string());
        *sv.place.borrow_mut() = Some(p.clone());
        p
    }

    /// A place named by its path from a statement (`shopping`, `app → todos`) is told
    /// apart by that path, so the same place has the same key in every compile of the
    /// program (the event runtime compiles it again for each event, and its ids must stay
    /// the same things); a place with no name of its own (`_`) by a number.
    pub fn new_place(&mut self, name: String) -> Rc<Place> {
        let key = if name.starts_with('_') {
            self.next_place += 1;
            self.next_place
        } else {
            // a hash of the path, with the top bit set so that it is never a number above
            name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
                | (1 << 63)
        };
        Rc::new(Place { key, name, thing: Default::default() })
    }

    /// The place of `sv` when it is a value's own, named by a path from a statement of the
    /// program that is no definition (`room`, `room → warmer`, `todos → rows → 4`): not a
    /// statement another narrows (`Counter`), nor one of the library's (`Html`), whose values
    /// read by other statements are new values of a definition, nor one that writes no `id`
    /// (`Shown`, read as the set of a field, `to: Shown`): what makes things is what writes
    /// ids (`vol.rs`, the program's things), and a value met with a statement that makes none
    /// is that value still, at its own place.
    pub fn thing_place(&mut self, sv: &StructV) -> Option<Rc<Place>> {
        let p = sv.place.borrow().clone().filter(|p| p.named())?;
        // (asked once a place: what makes it a thing's is the program's statements)
        match p.thing.get() {
            1 => return Some(p),
            2 => return None,
            _ => {}
        }
        let thing = self.thing_place_of(&p);
        p.thing.set(if thing { 1 } else { 2 });
        thing.then_some(p)
    }

    /// Whether `p`, a place named by a path, is a thing's own (`thing_place`).
    fn thing_place_of(&mut self, p: &Place) -> bool {
        self.thing_place_named(p).is_some()
    }

    fn thing_place_named(&mut self, p: &Place) -> Option<()> {
        let root = p.name.split(" → ").next().unwrap_or("");
        let &i = self.by_name.get(root)?;
        if i >= self.n_user || self.defs[i].lib {
            return None;
        }
        let makes_id = self.defs[i].sources.iter().any(|s| {
            let (Source::Stmt(st) | Source::Pat(st)) = s;
            super::events::makes_id(st)
        });
        if !makes_id {
            return None;
        }
        if self.narrowed_names.is_none() {
            let mut out = std::collections::HashSet::new();
            for d in &self.defs[..self.n_user] {
                for src in &d.sources {
                    let (Source::Stmt(st) | Source::Pat(st)) = src;
                    super::events::narrowed_in(st, &mut out);
                }
            }
            self.narrowed_names = Some(Rc::new(out));
        }
        (!self.narrowed_names.as_ref().unwrap().contains(root)).then_some(())
    }

    /// Gives a struct value the place `name` when it has none yet.
    pub fn place_at(&mut self, v: &V, name: impl FnOnce() -> String) {
        if let V::Struct(sv) = v {
            if sv.place.borrow().is_none() {
                let p = self.new_place(name());
                *sv.place.borrow_mut() = Some(p);
            }
        }
    }

    // ------------------------------------------------------------------ lookup

    pub fn lookup(&mut self, name: &ast::Name, env: &Env) -> R<V> {
        self.lookup_up(name, env, 0)
    }

    /// The name `up` names out from the nearest of that spelling: `^name` is the one the
    /// nearest hides (section 3). Each scope out has at most one name of a spelling; a file
    /// whose name hides the library's has both, its own nearer.
    pub fn lookup_up(&mut self, name: &ast::Name, env: &Env, up: u32) -> R<V> {
        // a set held as one value (`== S`) is read as the set itself
        self.lookup_held(name, env, up).map(V::read)
    }

    /// A field `f` read while it is being worked out: the innermost name of the program's own
    /// text being read then is where it was asked from (`self_reads`).
    #[cold]
    fn note_self_read(&mut self, f: &str) {
        for &n in self.name_reads.iter().rev() {
            // SAFETY: a name is in `name_reads` only while `lookup_held` borrows it
            let n = unsafe { &*n };
            if self.in_own_text(n.span) {
                if !self.self_reads.iter().any(|(at, _, _)| at.byte_range() == n.span.byte_range()) {
                    self.self_reads.push((n.span, n.name.to_string(), f.to_string()));
                }
                return;
            }
        }
    }

    fn lookup_held(&mut self, name: &ast::Name, env: &Env, up: u32) -> R<V> {
        // (asked by the `:` this name is the left of, before anything else is worked out)
        let raw = std::mem::take(&mut self.raw_top);
        let mut narrowed = None;
        let meaning = self.meaning_narrowed(name, env, up, &mut narrowed);
        self.lookup_meaning(name, env, up, raw, meaning, narrowed)
    }

    /// `lookup_held` of a name whose meaning was found (`meaning_narrowed`).
    pub(crate) fn lookup_meaning(&mut self, name: &ast::Name, env: &Env, up: u32, raw: bool, meaning: Meaning, narrowed: Option<V>) -> R<V> {
        // inside a `match` arm, the name it matched is the part of its value the arm takes
        // (section 5)
        // (the read itself is made as anywhere else, for what notes the fields a field
        // reads; its value is the one worked out already, met with what the arms say)
        if let Some(v) = narrowed {
            match &meaning {
                Meaning::Field(this) => {
                    self.note_read_of(this, &name.name);
                    self.field(this, &name.name, name.span)?;
                }
                Meaning::Slot(fr) => {
                    self.note_read_frame(fr, name.name);
                    self.frame_field_general(fr, name.name, name.span)?;
                }
                Meaning::Member(of, field) => {
                    self.field(of, field, name.span)?;
                }
                _ => {}
            }
            return Ok(v);
        }
        match meaning {
            Meaning::Field(this) => {
                self.note_read_of(&this, &name.name);
                self.name_reads.push(name as *const ast::Name);
                let r = self.field(&this, &name.name, name.span);
                self.name_reads.pop();
                return r;
            }
            Meaning::Slot(fr) => {
                self.note_read_frame(&fr, name.name);
                self.name_reads.push(name as *const ast::Name);
                let r = self.frame_field_general(&fr, name.name, name.span);
                self.name_reads.pop();
                return r;
            }
            Meaning::Member(of, field) => return self.field(&of, &field, name.span),
            Meaning::Local(v) => return Ok(v),
            Meaning::Def { i, file } => {
                if file {
                    self.defs[i].used.set(true);
                }
                let v = self.name_value(i)?;
                // read by an exported struct being lowered: a name of the file that is a
                // value not known is one value, the struct's field of that name. Read
                // where a value is needed without being one of its fields, it is noted
                // (`need`): the set is given as a copy of its own, which says which name
                // it is
                // (read where no exported struct is being lowered: noted, for `need` to name
                // the value it makes of it)
                if self.export_reads.is_none() && !self.defs[i].lib && is_value_set(&v) && !matches!(v, V::Ty(_)) {
                    if let Some(p) = own_ptr(&v) {
                        self.top_reads.insert(p, i);
                    }
                }
                let maps = if self.export_reads.is_some() { self.map_sets(&v) } else { vec![] };
                if self.export_reads.is_some() && !self.defs[i].lib && (is_value_set(&v) || !maps.is_empty()) {
                    let er = self.export_reads.as_ref().unwrap();
                    if er.fields.iter().any(|q| *q == name.name) {
                        // a field of its own of that name (not one listing it): the name is
                        // read two ways, and the two would silently be one input
                        if !er.listing.iter().any(|q| *q == name.name) && er.clash.is_none() {
                            let (def_at, through) = (self.defs[i].span, er.through.clone());
                            let er = self.export_reads.as_mut().unwrap();
                            er.clash = Some((name.name.to_string(), through, name.span, def_at));
                        }
                        let er = self.export_reads.as_ref().unwrap();
                        let inst = er.inst;
                        return self.make_member(v, Origin::Field(inst, Value::kw(&name.name)));
                    }
                    // a set of maps is read by `get` and `for`, not where a value is
                    // needed: its symbol is found where the struct is lowered
                    // (`map_set_name`)
                    if !maps.is_empty() {
                        let er = self.export_reads.as_mut().unwrap();
                        if !er.map_reads.iter().any(|q| *q == name.name) {
                            er.map_reads.push(name.name.to_string());
                        }
                        return Ok(self.top_ref(v));
                    }
                    if let Some((own, at)) = own_copy(&v) {
                        let er = self.export_reads.as_mut().unwrap();
                        er.sets.push((at, i, own.clone(), v.clone()));
                        return Ok(own);
                    }
                }
                // a topic is the list the event runtime gives it, read as it is: the list is
                // where an event sent to it goes (`inputs.rs`)
                if self.ins.as_ref().is_some_and(|ins| ins.input_of(&v).is_some()) {
                    return Ok(v);
                }
                let mut file_struct = false;
                if let (Some(er), V::Struct(_), false) = (&mut self.export_reads, &v, self.defs[i].lib) {
                    // (not itself: a struct that reads its own definition is worked out by
                    // that recursion)
                    if !er.fields.iter().any(|q| *q == name.name) && er.name != name.name {
                        let x = (name.name.to_string(), er.through.clone());
                        if !er.structs.contains(&x) {
                            er.structs.push(x);
                        }
                        file_struct = true;
                    }
                }
                // (a definition met with braces at once, `(next: { cs })`, is not copied to be
                // met: the meet is a new value, `raw_top`)
                // (a copy is made without the `:`s the definition was made by, `fresh`: one that
                // has none is the same either way)
                // (nor a term that stands for it: a copy is a new value, `inst`)
                if raw && matches!(&v, V::Struct(s) if s.refines.borrow().is_empty() && s.inst.get().is_none()) && self.export_reads.is_none() && self.ins.is_none() && !self.vol_on() && !self.for_rust {
                    return Ok(v);
                }
                let r = self.top_ref(v);
                if let (true, V::Struct(sv), Some(er)) = (file_struct, &r, &mut self.export_reads) {
                    er.struct_values.push(sv.clone());
                }
                return Ok(r);
            }
            Meaning::Outside => {}
        }
        {
            if up > 0 {
                // the one that is there, when there is one: `^` was one too many
                let nearer = !matches!(self.meaning(name, env, up - 1), Meaning::Outside);
                let hint = if nearer {
                    format!(
                        "`{}{}` already names the one there is",
                        "^".repeat(up as usize - 1),
                        name.name
                    )
                } else {
                    String::new()
                };
                return Err(Error::new(
                    "E-NAME",
                    name.span,
                    format!(
                        "nothing called `{}` is here for `{}{}` to name: no {} `{}` is hidden",
                        name.name,
                        "^".repeat(up as usize),
                        name.name,
                        if up == 1 { "other" } else { "further" },
                        name.name
                    ),
                )
                .with_help(hint));
            }
        }
        if let Some(v) = self.builtin(&name.name) {
            return Ok(v);
        }
        // a value the host gave by name (the event runtime's ids, `events.rs`)
        if let Some(v) = self.given.get(name.name.as_str()) {
            return Ok(v.clone());
        }
        // a Rust function or a Rust type named with `extern` (section 12; `externs.rs`)
        if let Some(v) = self.extern_name(&name.name, name.span)? {
            return Ok(v);
        }
        let e = Error::new(
            "E-NAME",
            name.span,
            format!("nothing called `{}` is here", name.name),
        );
        match self.name_hint(&name.name, env) {
            Some(h) => Err(e.with_help(h)),
            None => Err(e),
        }
    }

    /// What to say about a name nothing defines: what another language's word for it is
    /// called here, or the name in scope it is a slip of.
    pub fn name_hint(&self, name: &str, env: &Env) -> Option<String> {
        let other = match name {
            "null" | "nil" | "none" | "undefined" | "Nothing" | "Null" | "Nil" => {
                Some("a value that may be missing is a set with `None` in it, `Int32 | None` (section 10)")
            }
            "True" | "TRUE" => Some("the Bools are `true` and `false`"),
            "False" | "FALSE" => Some("the Bools are `true` and `false`"),
            "String" | "string" | "str" | "Text" | "text" => Some("the set of texts is `Str`"),
            "bool" | "Boolean" | "boolean" => Some("the set of the two Bools is `Bool`"),
            "int" | "Integer" | "integer" => {
                Some("the whole numbers are `Int`, and those of a size `Int8` … `Int64`, `UInt8` … `UInt64`")
            }
            "i8" | "i16" | "i32" | "i64" => Some("the whole numbers of a size are `Int8`, `Int16`, `Int32` and `Int64`"),
            "u8" | "u16" | "u32" | "u64" => Some("the whole numbers of a size from zero up are `UInt8`, `UInt16`, `UInt32` and `UInt64`"),
            "float" | "Float" | "double" | "Double" | "f64" | "Float64Value" => Some("Rust's `f64` is `F64` (and `f32` is `F32`); the numbers an `f64` holds, exactly, are the set `Float64`"),
            "f32" => Some("Rust's `f32` is `F32`; the numbers an `f32` holds are the set `Float32`"),
            "Numeric" | "Num" | "num" | "number" => Some("any number is `Number` (every number is exact); a number or one of Rust's floats is `Number | F64`"),
            "Any" | "any" | "Unknown" | "unknown" | "Object" | "object" => Some("anything is written `_`, and every struct `{}`"),
            "Never" | "Void" | "void" | "Bottom" => Some("the empty set is written `never`"),
            "Option" | "Maybe" | "Some" | "Just" => {
                Some("a value that may be missing is a set with `None` in it, `Int32 | None`; there is no wrapper around the value (section 10)")
            }
            "Result" | "Ok" | "Error" | "Either" => {
                Some("a failure is a value: the library's `Err: { error }`, or a kind of your own that joins `Failure` (`Odd: Failure: { id };`), in place of the result; `match` on it, or give a default with `or` (section 5)")
            }
            "Vec" | "Array" | "array" | "list" | "Seq" => Some("a list of any number of `T`s is `[T; _]`, and any list `List` (section 4)"),
            "HashMap" | "Dict" | "dict" | "map" => {
                Some("a map is a value given an entry for each `[key, value]` pair, `m[k for [k, v] in pairs]: v`, read `m[k] or d`, and `Map` gives it `keys`, `values` and `len` (sections 7 and 10)")
            }
            "len" | "length" | "size" => Some("the length of a list or a text is its field `len`: `xs.len`"),
            "print" | "println" | "echo" | "log" => {
                Some("nothing is printed: a program says what its names are, and Rust reads the names it sees (`name.build.visible: true;`, section 12)")
            }
            "filter" | "fold" | "reduce" | "foldl" | "foldr" => {
                Some("changing and choosing members is `for` (section 7), and carrying a value along a list is a list that mentions itself (section 8)")
            }
            "this" | "Self" | "self" => {
                Some("inside braces a field is named directly, `area: w * h`, and so is a field of what is on the left of `:`; the whole value is `self`, a member every struct has, written inside its braces (`^self` is the struct one out)")
            }
            _ => None,
        };
        if let Some(o) = other {
            return Some(o.to_string());
        }
        // the names that could have been meant: the fields and pattern names around the
        // place, the file's and its included files', the library's and the language's
        let mut names: Vec<String> = Vec::new();
        let mut cur = Some(env.clone());
        while let Some(e) = cur {
            match &e.frame {
                Frame::Struct { group, .. } | Frame::Slots { group, .. } => names.extend(group.names.borrow().iter().cloned()),
                Frame::Refined(r) => names.extend(r.iter().cloned()),
                Frame::Local(m) => names.extend(m.keys().map(|k| k.to_string())),
                Frame::Member { name, .. } => names.push(name.clone()),
                Frame::Scope(k) => names.extend(self.scope_seen[*k].keys().cloned()),
                Frame::File => names.extend(self.by_name.keys().cloned()),
                // (a name narrowed is said further out too)
                Frame::Library | Frame::Narrowed(_) => {}
            }
            cur = e.parent.clone();
        }
        names.extend(self.lib_by_name.keys().cloned());
        names.extend(
            ["Number", "Str", "Id"]
            .iter()
            .map(|n| n.to_string()),
        );
        names.retain(|n| n != name && !n.starts_with("__"));
        names.sort();
        names.dedup();
        super::library::closest(name, &names).map(|c| format!("did you mean `{c}`?"))
    }

    /// What a name written in `env` means, `up` names out (`lookup_up`, and where a
    /// definition is shown, `definition.rs`): the scopes from the nearest out, each with at
    /// most one name of a spelling.
    /// The definition `name` is in `by_name` (`which` 0), `lib_by_name` (1) or the names a
    /// scope sees (its number + 2), through `name_index`.
    pub(crate) fn index_of(&self, which: usize, name: Sym) -> Option<usize> {
        if let Some(&i) = self.name_index.borrow().get(&(which, name)) {
            return i;
        }
        let i = match which {
            0 => self.by_name.get(name.as_str()).copied(),
            1 => self.lib_by_name.get(name.as_str()).copied(),
            k => self.scope_seen[k - 2].get(name.as_str()).copied(),
        };
        self.name_index.borrow_mut().insert((which, name), i);
        i
    }

    pub fn meaning(&self, name: &ast::Name, env: &Env, up: u32) -> Meaning {
        self.meaning_narrowed(name, env, up, &mut None)
    }

    /// `meaning`, and in `narrowed` the value a `match` arm around narrows the name to, when
    /// the nearest name of that spelling is the one the `match` read (`Frame::Narrowed`).
    pub fn meaning_narrowed(&self, name: &ast::Name, env: &Env, up: u32, narrowed: &mut Option<V>) -> Meaning {
        let mut skip = up;
        // (the scopes looked through without holding them: a name is read very often)
        let mut cur: Option<&Env> = Some(env);
        // the library's definition of the name, as the scope after a file's own (looked up
        // only where a scope of a file is reached: most names are found nearer)
        let lib = || self.index_of(1, name.name);
        // the braces just inside a `Refined` frame: the value `A`'s fields are read from (a
        // struct, or a use worked out as a frame of slots)
        let mut inner: Option<(&Rc<Group>, Result<&Rc<StructV>, &Rc<super::interp::UseFrame>>)> = None;
        while let Some(e) = cur {
            match &e.frame {
                Frame::Refined(names) => {
                    if let Some((group, this)) = inner {
                        if names.contains(name.name.as_str()) && !group.has_name(name.name) {
                            if skip == 0 {
                                return match this {
                                    Ok(this) => Meaning::Field(this.clone()),
                                    Err(fr) => Meaning::Slot(fr.clone()),
                                };
                            }
                            skip -= 1;
                        }
                    }
                }
                Frame::Slots { group, fr } => {
                    inner = Some((group, Err(fr)));
                    if group.has_name(name.name) || self.owners.every_has_sym(name.name) {
                        if skip == 0 {
                            return Meaning::Slot(fr.clone());
                        }
                        skip -= 1;
                    }
                }
                Frame::Struct { group, this } => {
                    inner = Some((group, Ok(this)));
                    // (a member every struct has, `self`, is a name in any braces but those
                    // that copy it, `{ ..self, … }`: `owners.rs`)
                    if group.has_name(name.name)
                        || (self.owners.every_has_sym(name.name) && !group.kept_out.borrow().iter().any(|k| *k == name.name))
                    {
                        if skip == 0 {
                            return Meaning::Field(this.clone());
                        }
                        skip -= 1;
                    }
                }
                Frame::Member { name: n, of, field } => {
                    if *n == name.name {
                        if skip == 0 {
                            return Meaning::Member(of.clone(), field.clone());
                        }
                        skip -= 1;
                    }
                }
                Frame::Local(m) => {
                    if let Some(v) = m.get(&name.name) {
                        if skip == 0 {
                            return Meaning::Local(v.clone());
                        }
                        skip -= 1;
                    }
                }
                // (not a name of its own: the name further out is the one read, narrowed here)
                Frame::Narrowed(n) => {
                    if skip == 0 && narrowed.is_none() && n.of.is_none() && n.name == name.name {
                        *narrowed = Some(n.value.clone());
                    }
                }
                Frame::Library => {
                    if let Some(i) = lib() {
                        if skip == 0 {
                            return Meaning::Def { i, file: false };
                        }
                        skip -= 1;
                    }
                }
                Frame::File | Frame::Scope(_) => {
                    let found = match &e.frame {
                        Frame::Scope(k) => self.index_of(*k + 2, name.name),
                        _ => self.index_of(0, name.name),
                    };
                    // its own (or an included file's), then the library's
                    let second = match lib() {
                        Some(l) if found != Some(l) => Some(l),
                        _ => None,
                    };
                    for i in [found, second].into_iter().flatten() {
                        if skip == 0 {
                            return Meaning::Def { i, file: true };
                        }
                        skip -= 1;
                    }
                }
            }
            cur = e.parent.as_ref();
        }
        Meaning::Outside
    }

    /// The sets that come with the language (section 2): the leaves no statement can write.
    /// Every other named set (`Rational`, `Int`, `Int32`, `Float64`, `F64`, `Bool`) is written in the
    /// prelude (`prelude.graph`).
    pub fn builtin(&mut self, name: &str) -> Option<V> {
        // (each kept once: a set is read far more often than it is written)
        Some(match name {
            "Number" => V::Ty(self.builtins.0.get_or_insert_with(|| range(None, None, false)).clone()),
            "Str" => V::Ty(self.builtins.1.get_or_insert_with(|| Rc::new(Desc::Str)).clone()),
            "Id" => V::Ty(self.builtins.2.get_or_insert_with(|| Rc::new(Desc::Tags)).clone()),
            // the library's tags (section 10), kept in `opfields.rs`
            _ => return self.library_tag(name).map(V::Val),
        })
    }

    /// The two Bools, as the compiler keeps a Bool not known yet (the prelude's `Bool`).
    pub fn bool_set(&mut self) -> V {
        V::Union(Rc::new(vec![
            V::Val(self.cx.bool_val(true)),
            V::Val(self.cx.bool_val(false)),
        ]))
    }

    // ------------------------------------------------------------------ expressions

    /// The right of a statement: struct literals that are operands of `:` at its top are
    /// pieces of the one definition, and share its scope (section 3, "Saying it in pieces").
    pub fn eval_def(&mut self, e: &ast::Expr, env: &Env, group: &Rc<Group>) -> R<V> {
        self.eval_def_in(e, env, group, None)
    }

    /// `eval_def` of `e`, a part of the statement `pin` when given: kept alive by the literal
    /// that holds it, so that a set written there is kept by where it is (`kept_set`).
    pub fn eval_def_in(&mut self, e: &ast::Expr, env: &Env, group: &Rc<Group>, pin: Option<&Rc<ast::Statement>>) -> R<V> {
        // (the tail of a field is only the expression itself, not a piece of it)
        let tail = std::mem::take(&mut self.tail_here);
        match &e.kind {
            ast::ExprKind::Binary {
                op: ast::BinOp::Both,
                left,
                right,
                ..
            } => {
                let a = self.eval_def_in(left, env, group, pin)?;
                let env_b = self.refined_env(&a, right, env)?;
                // (`S: e` in the tail of a field: `e` is in the tail too, and when it leaves a
                // read to the field's work (`tail_req`), `S` is met with the read's value
                // once it is worked out, as here (`tail_chain`, `TailSet`). Near the top, the
                // read is made one level deeper, as written: the same answer, with fewer
                // checks made after the chain than the loop makes (`SET_TAIL_DEPTH`))
                self.tail_here = tail && self.depth >= SET_TAIL_DEPTH;
                let b = self.eval_def_in(right, &env_b, group, pin)?;
                if tail && self.tail_req.is_some() {
                    let (left_q, right_q) = (self.quoted_of(left), self.quoted_of(right));
                    self.tail_sets.push(TailSet { a, left_q, right_q, span: e.span });
                    return Ok(V::Any);
                }
                self.refine(left, right, a, b, e.span)
            }
            ast::ExprKind::Struct { entries } => {
                self.make_struct(e, entries, env, Some(group.clone()))
            }
            _ if pin.is_some() && set_form(e) => self.kept_set(e, env, pin.unwrap()),
            _ => {
                self.tail_here = tail;
                self.eval(e, env)
            }
        }
    }

    /// The value of `e`, a set written with names of the library and of the language,
    /// literals, `|` and `[S; _]` (`set_form`): the same wherever it is written, so worked out
    /// once where it is written and kept (as `[S; _]` is, `same_sets`), each use given that
    /// value (a struct in it as a new value of the same definition, as reading the name gives
    /// one, `top_ref`). Not kept while only sets are asked (`declare`), nor for tooling's
    /// notes of what each name is (`uses`).
    pub(crate) fn kept_set(&mut self, e: &ast::Expr, env: &Env, pin: &Rc<ast::Statement>) -> R<V> {
        if self.declare != 0 || self.uses.is_some() || self.export_reads.is_some() || self.ins.is_some() {
            return self.eval(e, env);
        }
        let key = e as *const ast::Expr as usize;
        if let ast::ExprKind::Repeat { .. } = e.kind {
            if let Some(Some(v)) = self.same_sets.get(&key) {
                return Ok(v.clone());
            }
            return self.eval(e, env);
        }
        match self.kept_sets.get(&key) {
            Some((_, Some(v))) => {
                let v = v.clone();
                // (a name's value as reading the name gives it, `top_ref`)
                return Ok(match e.kind {
                    ast::ExprKind::Name(_) => self.top_ref(v),
                    _ => v,
                });
            }
            Some((_, None)) => return self.eval(e, env),
            None => {}
        }
        let global = super::strict::free_names(e).iter().all(|n| {
            let name = ast::Name { name: Sym::from(n.clone()), span: e.span };
            let mut narrowed = None;
            let m = self.meaning_narrowed(&name, env, 0, &mut narrowed);
            narrowed.is_none()
                && match m {
                    Meaning::Def { i, .. } => self.defs[i].lib,
                    // (a set of the language; not a value the host gives by name)
                    Meaning::Outside => self.builtin(n).is_some(),
                    _ => false,
                }
        });
        let v = self.eval(e, env)?;
        if self.keeps() {
            // (a name's value as the name's definition holds it, given again through `top_ref`;
            // any other set only when it holds no struct: a set holding structs is made anew
            // each time, and its parts told apart by where they are kept, `is_every_list`)
            let kept = (global && match e.kind {
                ast::ExprKind::Name(_) => !matches!(v, V::Lazy(_) | V::Gen(..) | V::Map(_) | V::Listed(_)),
                _ => keepable_set(&v),
            })
            .then(|| v.clone());
            self.kept_sets.insert(key, (pin.clone(), kept));
        }
        Ok(v)
    }

    /// `A: B` (section 3, "Combining"): `B` refines `A`. The value is what is in both; when
    /// both are structs, the value keeps which of its pieces came from which side, so that a
    /// field `A` says something about is checked to be only narrowed by `B` where it is
    /// worked out (`field_statements`).
    pub fn refine(&mut self, left: &ast::Expr, right: &ast::Expr, a: V, b: V, span: Span) -> R<V> {
        self.refine_named(a, b, span, |ev| {
            let braces = matches!(right.kind, ast::ExprKind::Struct { .. });
            let right_q = if braces { ev.key_of(None, "`{ … }`") } else { ev.quoted_of(right) };
            (ev.quoted_of(left), right_q, braces)
        })
    }

    /// `A: B` as `refine`, its two sides as written given by `names` (asked only when both
    /// are structs): the left, the right, and whether the right is braces.
    fn refine_named(&mut self, a: V, b: V, span: Span, names: impl FnOnce(&mut Ev) -> (Rc<str>, Rc<str>, bool)) -> R<V> {
        let resolve = |ev: &mut Ev, v: V| -> R<V> {
            Ok(match v {
                V::Lazy(i) => ev.resolve_lazy(i)?.unwrap_or(V::Lazy(i)),
                other => other,
            })
        };
        let (a, b) = (resolve(self, a)?, resolve(self, b)?);
        let (sa, sb) = match (&a, &b) {
            (V::Struct(x), V::Struct(y)) => (Some(x.clone()), Some(y.clone())),
            _ => (None, None),
        };
        let names = match (&sa, &sb) {
            (Some(x), Some(y)) => {
                let n = names(self);
                self.note_refine(&n.0, x, y);
                Some(n)
            }
            _ => None,
        };
        // (the pieces of each side kept as they are: the `:` is checked piece by piece, `Refine`)
        self.refining += 1;
        let r = self.meet(a, b, span);
        self.refining -= 1;
        let r = r?;
        if let (Some(sa), Some(sb), V::Struct(m)) = (sa, sb, &r) {
            let mid = sa.pieces.len();
            // (met field by field: the pieces of the left, then the right's; not the answer
            // of a type's own `both`, `setkinds.rs`)
            let theirs = |k: usize| sb.pieces.iter().any(|q| matches!(q, Piece::Lit { lit, .. } if lit.key == k));
            let pieces_of_both = m.pieces[mid.min(m.pieces.len())..]
                .iter()
                .all(|p| !matches!(p, Piece::Lit { lit, .. } if !theirs(lit.key)));
            // (two sets that stand for a set meet as sets, `setkinds.rs`: neither narrows the
            // other as data)
            let two_sets = super::setkinds::stands_for_a_set(&V::Struct(sa.clone()))
                && super::setkinds::stands_for_a_set(&V::Struct(sb.clone()));
            let fresh = m.pieces.len() > mid
                && pieces_of_both
                && !two_sets
                && m.memo.borrow().is_empty()
                && Rc::strong_count(m) == 1;
            if fresh {
                let (left, right, braces) = names.expect("both sides are structs");
                let mut refines = m.refines.borrow_mut();
                // (as long as its `:`s, most often one: a struct lives as long as its value)
                refines.reserve_exact(1);
                refines.push(super::val::Refine {
                    start: 0,
                    mid,
                    end: m.pieces.len(),
                    left,
                    at: span,
                    braces,
                    right,
                });
            }
        }
        Ok(r)
    }

    /// The fields `sv` is known to have (`StructV::fields`), shared by every struct made of
    /// the same literals.
    pub fn struct_fields(&mut self, sv: &StructV) -> Rc<BTreeSet<String>> {
        let Some(key) = sv.names_key() else {
            return Rc::new(sv.fields());
        };
        if let [Piece::Lit { lit, .. }] = &sv.pieces[..] {
            return lit.written.clone();
        }
        if let Some(f) = self.fields_cache.get(&key[..]) {
            return f.clone();
        }
        let f = Rc::new(sv.fields());
        self.fields_cache.insert(key.to_vec(), f.clone());
        f
    }

    /// The scope `B` of `A: B` is read in: when `B` is braces, `A`'s fields are names in
    /// them, as their own fields are (section 3, "Combining"). Fields that other statements
    /// about the same name bring are not: only the left of this `:`.
    pub fn refined_env(&mut self, a: &V, right: &ast::Expr, env: &Env) -> R<Env> {
        if !matches!(right.kind, ast::ExprKind::Struct { .. }) {
            return Ok(env.clone());
        }
        let a = match a {
            V::Lazy(i) => self.resolve_lazy(*i)?.unwrap_or(V::Lazy(*i)),
            other => other.clone(),
        };
        let V::Struct(sv) = &a else {
            return Ok(env.clone());
        };
        // (the same definition's fields each time it is narrowed: one set, shared)
        let key = sv.names_key();
        if let Some(key) = &key {
            if let Some(names) = self.refined_names.get(&key[..]) {
                return Ok(if names.is_empty() { env.clone() } else { push(env, Frame::Refined(names.clone())) });
            }
        }
        let names = Rc::new(sv.fields());
        if let Some(key) = key {
            self.refined_names.insert(key.to_vec(), names.clone());
        }
        if names.is_empty() {
            return Ok(env.clone());
        }
        Ok(push(env, Frame::Refined(names)))
    }

    pub fn eval(&mut self, e: &ast::Expr, env: &Env) -> R<V> {
        self.enter(e.span)?;
        // (only this expression is in the tail of the field being worked out, `tail_here`:
        // nothing it works out on the way is)
        let tail = std::mem::take(&mut self.tail_here);
        let mut r = stacker::maybe_grow(64 * 1024, 4 * 1024 * 1024, || self.eval_inner(e, env, tail));
        self.leave();
        if let Err(err) = &mut r {
            self.tell_in_own_text(err, e.span);
        }
        r
    }

    /// The value of a literal written without a suffix (`true`, `"/"`, `0`), as `eval` gives it,
    /// with no step: a literal is its value wherever it is written. `None` for anything else.
    pub(crate) fn literal_now(&mut self, e: &ast::Expr, env: &Env) -> R<Option<V>> {
        if self.uses.is_some() {
            return Ok(None);
        }
        use ast::ExprKind as K;
        Ok(match &e.kind {
            K::Bool(b) => Some(V::Val(self.cx.bool_val(*b))),
            K::Text(_) => Some(self.eval_inner(e, env, false)?),
            // (one that has no value is told as `eval` tells it)
            K::Number(n) if n.suffix.is_none() => self.literal_value(n, e.span, env).ok(),
            _ => None,
        })
    }

    /// `eval` of braces `right` written right of `d: ` (`make_struct_on`).
    fn eval_braces_on(&mut self, right: &ast::Expr, entries: &[ast::Entry], env: &Env, d: &Rc<StructV>, left: &ast::Expr, at: Span) -> R<(V, bool)> {
        self.enter(right.span)?;
        self.tail_here = false;
        let mut r = stacker::maybe_grow(64 * 1024, 4 * 1024 * 1024, || self.make_struct_on(right, entries, env, None, Some((d, left, at))));
        self.leave();
        if let Err(err) = &mut r {
            self.tell_in_own_text(err, right.span);
        }
        r
    }

    /// A warning when a name read beside `..x` is a field the copy brought in, and a name of
    /// the same spelling is outside the braces: the reader may take it for that one. (The
    /// name after `..` itself keeps its outer meaning, OPEN_QUESTIONS 101.)
    pub(crate) fn lint_copied_name(&mut self, n: &ast::Name, env: &Env) {
        // (a name the library writes is never the program's own text, where alone this warns)
        if in_library(env) && !graph_syntax::in_macro() {
            return;
        }
        // (the scopes looked through without holding them: a name is read very often)
        let mut cur: Option<&Env> = Some(env);
        while let Some(e) = cur {
            match &e.frame {
                Frame::Struct { group, this } => {
                    if group.has_name(n.name) {
                        let Some((lit, k)) = group.copied.borrow().get(n.name.as_str()).cloned() else { return };
                        let this = this.clone();
                        let r = n.span.byte_range();
                        if !self.in_own_text(n.span) || !self.copy_names_checked.insert((r.start, r.end)) {
                            return;
                        }
                        let other = match self.meaning(n, env, 1) {
                            Meaning::Outside => false,
                            Meaning::Field(t) => !Rc::ptr_eq(&t, &this),
                            _ => true,
                        };
                        if other {
                            let from = quoted(&lit.copies[k]).trim_matches('`').to_string();
                            self.warn(
                                super::Error::new(
                                    "W-COPY-HIDES",
                                    n.span,
                                    format!(
                                        "`{0}` here is the field `..{from}` copies, which hides the `{0}` outside these braces",
                                        n.name
                                    ),
                                )
                                .with_because("the fields `..` copies are names in its braces (Copying)")
                                .with_help(format!("write `{from}.{0}` for the copied field, or `^{0}` for the one outside", n.name)),
                            );
                        }
                        return;
                    }
                }
                // (a use worked out as a frame of slots copies nothing, `plain_lit`)
                Frame::Slots { group, .. } if group.has_name(n.name) => return,
                Frame::Refined(names) if names.contains(n.name.as_str()) => return,
                Frame::Local(m) if m.contains_key(&n.name) => return,
                Frame::Member { name, .. } if *name == n.name => return,
                Frame::File | Frame::Scope(_) | Frame::Library => return,
                _ => {}
            }
            cur = e.parent.as_ref();
        }
    }

    /// Whether a place is in the program's own file (not in an included file, nor in the
    /// library). A place of no token is not.
    pub(crate) fn in_own_text(&self, at: Span) -> bool {
        let r = at.byte_range();
        if r.start == 0 && r.end == 0 {
            return false;
        }
        // inside `graph!` every place is one of the invocation's tokens
        if graph_syntax::in_macro() {
            return true;
        }
        match self.scope_places.get(&0) {
            // (two places join only when they are in one text)
            Some(own) => own.join(at).is_some(),
            None => true,
        }
    }

    /// How an error names the file a place is in, when it is a part of the program
    /// (`tuning.graph`) or a file of an included list: `None` for the program's own text, the
    /// library, or a file found by its scope.
    pub(crate) fn file_of(&self, at: Span) -> Option<String> {
        if let Some(p) = self.part_of(at) {
            return Some(format!("`{}`, read as part of the program", p.path));
        }
        self.file_places.iter().find(|(p, _)| p.join(at).is_some()).map(|(_, n)| n.clone())
    }

    /// The part of the program (`tuning.graph`) whose text a place is in.
    pub(crate) fn part_of(&self, at: Span) -> Option<&ast::ProgramPart> {
        let r = at.byte_range();
        if r.start == 0 && r.end == 0 || graph_syntax::in_macro() {
            return None;
        }
        self.parts
            .iter()
            .find(|p| p.place.byte_range().end > 0 && p.place.join(at).is_some())
    }

    /// An error met in another file (the library, an included file) while working out the
    /// program's expression at `here`: told at `here`, the innermost place of the program that
    /// led there, with where it was met as one more step of why. Its line is a line of that
    /// other file, and would otherwise be shown as a line of the program.
    pub(crate) fn tell_in_own_text(&self, err: &mut super::Error, here: Span) {
        if self.lenient > 0 || !err.has_place() || self.in_own_text(err.at) || !self.in_own_text(here) {
            return;
        }
        let at = err.at;
        let file = self
            .file_of(at)
            .or_else(|| {
                self.scope_places
                    .iter()
                    .find(|(k, place)| **k != 0 && place.join(at).is_some())
                    .map(|(k, _)| match self.scope_modules.get(*k).cloned().flatten() {
                        Some(m) => format!("the included file `{m}`"),
                        None => "an included file".to_string(),
                    })
            })
            .unwrap_or_else(|| "the library".to_string());
        let line = err.line();
        err.because.push(format!("met at line {line} of {file}, while working this out"));
        err.at = here;
        err.fix = None;
    }

    /// Whether `a`, the left of an `or`, is a Bool, or a set of Bools: then `or` is the
    /// language's own, of two Bools. (What a field is said to be, `declare`, counts as one.)
    fn bool_side(&mut self, a: &V) -> bool {
        match a {
            V::Val(x) => self.cx.as_bool(x).is_some(),
            V::Res(_, s) if matches!(**s, V::Any) => true,
            V::Res(t, _) => *self.cx.term_desc[*t as usize] == *self.cx.d_bool,
            V::Choice(_, x, y) => self.bool_side(x) && self.bool_side(y),
            V::Guarded(_, x) => self.bool_side(x),
            V::Union(xs) => xs.iter().all(|x| self.bool_side(x)),
            V::Any | V::Never => true,
            _ => false,
        }
    }

    pub(crate) fn eval_inner(&mut self, e: &ast::Expr, env: &Env, tail: bool) -> R<V> {
        use ast::ExprKind as K;
        match &e.kind {
            K::Number(n) => self.literal_value(n, e.span, env),
            // (made once for where it is written: the node is the program's, kept, and the
            // text checked)
            K::Text(s) => {
                let at = s.as_ptr() as usize;
                if let Some(t) = self.text_lits.get(&at) {
                    if **t == **s {
                        return Ok(V::Val(Value::Str(t.clone())));
                    }
                }
                let t: Rc<str> = Rc::from(s.as_str());
                self.text_lits.insert(at, t.clone());
                Ok(V::Val(Value::Str(t)))
            }
            K::Regex(r) => {
                let v = self.regex_value(r, e.span)?;
                // (a regex written as one, `r"[a-z]+"`: the card writes it as written)
                if let V::Regex(x) = &v {
                    x.written.set(true);
                }
                Ok(v)
            }
            K::Is { value, pattern } => self.eval_is(e, value, pattern, env),
            K::Bool(b) => Ok(V::Val(self.cx.bool_val(*b))),
            K::Name(n) => {
                let r = self.lookup(n, env);
                self.note_name(n, 0, env, &r);
                self.lint_copied_name(n, env);
                r
            }
            K::Outer { name, up } => {
                let r = self.lookup_up(name, env, *up);
                self.note_name(name, *up, env, &r);
                r
            }
            K::Any => Ok(V::Any),
            K::Never => Ok(V::Never),
            K::Id { shown, field } => {
                // written in the braces of a field of its statement (`Counter: { plus: button:
                // EventHandler: { id, … } }`), not in the statement's own: the thing at that
                // field of each value, its path (`counter → plus`; book, "Identity")
                if field.as_deref().is_some_and(|f| f != "id") {
                    if let Some(v) = self.id_at_place(e.span, env) {
                        return Ok(V::Val(v));
                    }
                }
                let lib = in_library(env);
                Ok(V::Val(self.tag_value_in(e.span, shown.as_deref().unwrap_or("id"), lib)))
            }
            // a field name as a value: its text (OPEN_QUESTIONS 8)
            K::FieldName(n) => Ok(super::forc::field_name_value(&n.name)),
            K::Field { base, name } => {
                if name.name == "value" && super::interp::is_use(base) {
                    self.lint_value_read(base, env);
                }
                // a read of a use of a definition, `(D: { … }).f`, worked out by the value
                // interpreter where it is on (`interp.rs`, DESIGN_OPTIMIZER §12.8)
                if self.interp != super::interp::Interp::Off && super::interp::is_use(base) {
                    if let Some(r) = self.interp_read(e, base, name, env, tail) {
                        return r;
                    }
                }
                self.field_read(base, name, env, tail)
            }
            K::Index { base, index } if matches!(base.kind, K::Id { .. }) => {
                let K::Id { shown, field } = &base.kind else { unreachable!() };
                let k = self.eval(index, env)?;
                let k = match k {
                    V::Lazy(i) => self.resolve_lazy(i)?.unwrap_or(V::Lazy(i)),
                    other => other,
                };
                match k {
                    V::Val(k) => {
                        let t = self.keyed_id(base.span, shown.as_deref(), field.as_deref(), k, env);
                        self.place_by_id(&t, env);
                        Ok(V::Val(t))
                    }
                    V::Never => Ok(V::Never),
                    V::Res(..) => unsupported(
                        index.span,
                        "`id[k]` with a key known only while the program runs",
                    ),
                    _ => err(
                        "E-ID-KEY",
                        index.span,
                        "the key of `id[k]` is one value: a number, a text, a Bool or an id",
                    ),
                }
            }
            K::Index { base, index } => {
                // a member of a rule read at a struct key, `R[{ a: x }]`, worked out by the
                // value interpreter as a use where it is on (`interp.rs`, `irule_read`)
                if self.interp != super::interp::Interp::Off && matches!(base.kind, K::Name(_)) && matches!(index.kind, K::Struct { .. }) {
                    if let Some(r) = self.interp_rule(e, base, index, env) {
                        return r;
                    }
                }
                let b = self.eval(base, env)?;
                let i = self.eval(index, env)?;
                if let V::Val(Value::Str(k)) = &i {
                    self.note_read(&b, k);
                }
                // a field read by its name is named as the program writes the value, as
                // `.name` is: "nothing says `s` (a struct) has a field `z`"
                // (a position keeps its own words: a field named by a text is the one named)
                let by_text = matches!(i, V::Val(Value::Str(_))) || matches!(&i, V::Res(_, s) if matches!(&**s, V::Union(_) | V::Ty(_)) && self.value_shape(&i).0 != "number");
                self.index(b, i, e.span).map_err(|mut e| {
                    // (a help that names the field meant names the value as written: `point.x`)
                    if e.code == "E-NO-ENTRIES" {
                        let q = quoted(base);
                        if let (Some(h), Some(name)) = (e.help.as_mut(), q.strip_prefix('`').and_then(|q| q.strip_suffix('`'))) {
                            if !name.ends_with('…') {
                                *h = h.replace("`x.", &format!("`{name}.")).replace("`xs.", &format!("`{name}."));
                            }
                        }
                    }
                    let lead = "nothing says this ";
                    let mid = " has a field `";
                    if by_text && e.code == "E-NO-FIELD" && e.message.starts_with(lead) {
                        if let Some(at) = e.message.find(mid) {
                            let kind = e.message[lead.len()..at].to_string();
                            let q = quoted(base);
                            if !q.ends_with("…`") {
                                e.message = format!("nothing says {q} ({}){}", article(&kind), &e.message[at..]);
                            }
                        }
                    }
                    e
                })
            }
            K::Slice { base, from, to } => {
                let b = self.eval(base, env)?;
                let f = match from {
                    Some(x) => Some(self.eval(x, env)?),
                    None => None,
                };
                let t = match to {
                    Some(x) => Some(self.eval(x, env)?),
                    None => None,
                };
                self.slice(b, f, t, e.span)
            }
            K::Range { from, to } => {
                let f = self.eval(from, env)?;
                let t = match to {
                    Some(x) => Some(self.eval(x, env)?),
                    None => None,
                };
                self.range(f, t, e.span)
            }
            K::Neg(x) => {
                let v = self.eval(x, env)?;
                self.negate(v, e.span)
            }
            K::Not(x) => {
                let v = self.eval(x, env)?;
                self.not(v, e.span)
            }
            K::Bound { op, value, .. } => {
                let v = self.eval(value, env)?;
                // `== S` for a set `S`: the set held as one value (OPEN_QUESTIONS 1 (a)), not
                // "equal to some member of `S`"
                if *op == ast::Compare::Eq {
                    let s = match v {
                        V::Lazy(i) => self.resolve_lazy(i)?.unwrap_or(V::Lazy(i)),
                        other => other,
                    };
                    // (a struct too: one whose fields nobody narrows is the set of its values, and
                    // one known is held as that one value)
                    if (!s.is_value() || matches!(s, V::Struct(_))) && !matches!(s, V::Lazy(_)) {
                        return Ok(V::Held(Rc::new(s)));
                    }
                    let v = self.need(s, value.span)?;
                    return Ok(V::Cmp(*op, Rc::new(v)));
                }
                let v = self.need(v, value.span)?;
                Ok(V::Cmp(*op, Rc::new(v)))
            }
            K::In(xs) => {
                let v = self.eval(xs, env)?;
                self.members_in(v, e.span)
            }
            K::Section(body) => self.section_value(body, env),
            K::Subject => {
                let n = ast::Name {
                    name: graph_syntax::book::Sym::from(super::sections::SUBJECT.to_string()),
                    span: e.span,
                };
                self.lookup(&n, env)
            }
            K::Binary {
                op, left, right, ..
            } => {
                // `D: { … }` with `D` a name of a definition: `D`'s value is met with the braces
                // as it is, not as a new copy of it, since the meet is a new value; where the
                // meet is that value itself (braces that say nothing), it is copied then
                let raw = *op == ast::BinOp::Both
                    && matches!(right.kind, K::Struct { .. })
                    && matches!(left.kind, K::Name(_))
                   ;
                self.raw_top = raw;
                let a = self.eval(left, env);
                self.raw_top = false;
                let a = a?;
                // `a or b` of a value that is no Bool: the member of the prelude's table
                // `operators.or` at `{ left: a, right: b }` (OPEN_QUESTIONS 147): `b` where `a`
                // is a `Failure`, else `a`. `b` is worked out only where the rule reads it
                // (151: nothing is worked out unless it is read)
                if *op == ast::BinOp::Or {
                    let a = self.need(a, left.span)?;
                    if !self.bool_side(&a) {
                        return self.pair_answer_later("or", &a, right, env, e.span);
                    }
                    let b = self.eval(right, env)?;
                    return self.binary_op(e, op, left, right, a, b, env);
                }
                let def = match &a {
                    V::Struct(s) if raw => Some(s.clone()),
                    _ => None,
                };
                let b = if *op == ast::BinOp::Both {
                    let env_b = self.refined_env(&a, right, env)?;
                    match (&def, &right.kind) {
                        // (`D: { … }`: met as the braces are made, when that is the meet)
                        (Some(d), K::Struct { entries }) => {
                            let d = d.clone();
                            let (b, joined) = self.eval_braces_on(right, entries, &env_b, &d, left, e.span)?;
                            if joined {
                                return Ok(b);
                            }
                            b
                        }
                        _ => self.eval(right, &env_b)?,
                    }
                } else {
                    self.eval(right, env)?
                };
                let r = self.binary_op(e, op, left, right, a, b, env);
                match (def, r) {
                    (Some(d), Ok(V::Struct(m))) if Rc::ptr_eq(&d, &m) => Ok(V::Struct(m.fresh(&self.made))),
                    (_, r) => r,
                }
            }
            K::List { items, rest } => {
                let mut vs = Vec::with_capacity(items.len());
                for it in items {
                    vs.push(self.eval(it, env)?);
                }
                let tail = match rest {
                    Some(r) => Some(self.eval(r, env)?),
                    None => None,
                };
                Ok(self.make_list(vs, tail))
            }
            K::Concat { parts, walk } => self.eval_concat(parts, walk, env, e.span),
            K::Repeat { group, count } => {
                // (a set of lists that reads only names of files and of the library is the same
                // set wherever it is written: `cs: [Str; _]` in a definition narrowed again at
                // each step)
                let key = e as *const ast::Expr as usize;
                match self.same_sets.get(&key) {
                    Some(Some(v)) if self.declare == 0 => return Ok(v.clone()),
                    Some(None) => return self.eval_repeat(group, count, env, e.span),
                    _ => {}
                }
                let global = super::strict::free_names(e).iter().all(|n| {
                    let name = ast::Name { name: graph_syntax::book::Sym::from(n.clone()), span: e.span };
                    // (a name a `match` arm narrows is less there than elsewhere)
                    let mut narrowed = None;
                    let m = self.meaning_narrowed(&name, env, 0, &mut narrowed);
                    narrowed.is_none() && matches!(m, Meaning::Def { .. } | Meaning::Outside)
                });
                let v = self.eval_repeat(group, count, env, e.span)?;
                if !self.keeps() {
                } else if !global {
                    self.same_sets.insert(key, None);
                } else if self.declare == 0 && pure_set(&v) {
                    self.same_sets.insert(key, Some(v.clone()));
                }
                Ok(v)
            }
            K::Struct { entries } => self.make_struct(e, entries, env, None),
            K::ListFor(f) => self.eval_list_for(f, env, e.span),
            K::StructFor(f) => self.eval_struct_for(f, env, e.span),
            K::Match { subject, arms } => {
                if self.declare > 0 {
                    return Ok(V::Any);
                }
                self.eval_match(subject, arms, env, e.span, tail)
            }
        }
    }

    /// `base.name`, a field read as `eval` works it out (`K::Field`).
    pub(crate) fn field_read(&mut self, base: &ast::Expr, name: &ast::Name, env: &Env, tail: bool) -> R<V> {
        let b = self.eval(base, env)?;
        if !in_library(env) {
            self.note_read(&b, &name.name);
        }
        // inside a `match` arm on this field of this value, the part the arm takes
        // (section 5)
        if env.narrowed_fields {
            if let Some(v) = narrowed_field(env, &b, &name.name) {
                // (the read itself made as anywhere else, `lookup_held`)
                self.get_field(b, &name.name, name.span)?;
                return Ok(v);
            }
        }
        // in the tail of a field being worked out: the read is left to the field's
        // work, which goes on with it in a loop (`tail_chain`), not one level deeper
        if tail && self.uses.is_none() {
            if let V::Struct(sv) = &b {
                if sv.has(&name.name) && !matches!(name.name.as_str(), "repr" | "display") {
                    self.tail_req = Some(TailRead { sv: sv.clone(), f: name.name, lib: in_library(env) });
                    return Ok(V::Any);
                }
            }
        }
        let kept = self.uses.is_some().then(|| b.clone());
        // (a value that is a failure, not one that may be: said so)
        let is_failure = matches!(&b, V::Val(Value::Tag(..)));
        let r = self.get_field(b, &name.name, name.span);
        // a field the program reads names the value as the program writes it, a
        // field of one of the library's definitions too (`menu.at` is `at`)
        // (and each value of a choice it is, `match menu.at { NotUnique => …, m => … }`)
        if let (Ok(v), false) = (&r, in_library(env)) {
            self.name_terms_of(v, &name.name, true);
        }
        if let Some(b) = kept {
            self.note_field(name, env, b, &r);
        }
        // the value is named as the program writes it: "nothing says `point` (a
        // struct) has a field `z`"
        r.map_err(|e| read_error(e, base, name, is_failure))
    }

    /// `a op b` for the values `a` and `b` of the two sides of an operator. Kept out of
    /// `eval_inner`, which is on the stack once for every level of work that goes deep (a set
    /// that mentions itself): what only an operator needs is not kept in its frame.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn binary_op(
        &mut self,
        e: &ast::Expr,
        op: &ast::BinOp,
        left: &Box<ast::Expr>,
        right: &Box<ast::Expr>,
        a: V,
        b: V,
        env: &Env,
    ) -> R<V> {
        // (two known values of one kind the language answers itself: chosen by their kinds)
        if let (V::Val(x), V::Val(y)) = (&a, &b) {
            if let Some(v) = self.ivals_op(*op, x, y) {
                return Ok(v);
            }
        }
        let sides = [(left, a.clone()), (right, b.clone())];
        let r = match op {
            ast::BinOp::Both => self.refine(left, right, a, b, e.span),
            ast::BinOp::Either => self.either_of(a, b, e.span),
            ast::BinOp::And | ast::BinOp::Or => self.logic(*op, a, b, e.span),
            ast::BinOp::Compare(c) => self.compare(*c, a, b, e.span),
            _ => self.arith(*op, a, b, e.span),
        };
        if let Ok(V::Res(t, _)) = &r {
            if !in_library(env) {
                self.name_operands(*t, &sides, env);
            }
        }
        // an operator works on values (section 3): say which side has none, and why
        // when the side shows it
        match r {
            Err(mut err) if err.code == "E-NEVER" && err.message == "this has no value: its set is empty" => {
                if let Some((side, _)) = sides.iter().find(|(_, v)| v.is_never()) {
                    let why = match self.why_empty(side, env) {
                        Some(w) => format!(": {w}"),
                        None => String::new(),
                    };
                    err.message = format!(
                        "{} has no value for `{}` to work on: its set is empty (`never`){why}",
                        quoted(side),
                        op.text()
                    );
                }
                Err(err)
            }
            // a side given later whose set holds a `Failure` beside other values (`xs.first`
            // of a list that arrives, `Int32 | None`): refused as a read into it is
            Err(err) if err.code == "E-NO-FIELD" && self.side_may_fail(&sides).is_some() => {
                let (side, shown) = self.side_may_fail(&sides).expect("just found");
                Err(operand_may_fail(err.at, op, side, &shown))
            }
            // `None` reached an operator from a member read at a key no rule is about (or a
            // position no member is at): say so, rather than that `None` has no `add`
            Err(err) if err.code == "E-NO-FIELD" && err.message.contains("`None`") => {
                Err(self.why_none(err, op, &sides, env))
            }
            r => r,
        }
    }

    /// The first side of an operator that is a value given later whose set holds a failure
    /// id beside other values (`xs.first`, `Int32 | None`), with the failure's name.
    fn side_may_fail<'a>(&mut self, sides: &[(&'a Box<ast::Expr>, V); 2]) -> Option<(&'a ast::Expr, String)> {
        for (side, v) in sides {
            let V::Res(_, s) = v else { continue };
            if let Ok(Some(shown)) = self.failure_id_among(s, Span::call_site()) {
                return Some((side, shown));
            }
        }
        None
    }

    /// An operator refused `None` (`E-NO-FIELD`): where a side is a member read (`x[k]`) that
    /// may be `None`, the error names that read, the keys it may be read at and those its
    /// rules are about (book, "Members at a key").
    #[cold]
    fn why_none(&mut self, err: Error, op: &ast::BinOp, sides: &[(&Box<ast::Expr>, V); 2], env: &Env) -> Error {
        let Some(V::Val(none)) = Some(self.none_value()) else {
            return err;
        };
        fn holds(v: &V, none: &Value) -> bool {
            match v {
                V::Val(x) => x == none,
                V::Union(xs) => xs.iter().any(|x| holds(x, none)),
                V::Choice(_, a, b) => holds(a, none) || holds(b, none),
                V::Guarded(_, x) => holds(x, none),
                _ => false,
            }
        }
        for (side, v) in sides {
            let ast::ExprKind::Index { base, index } = &side.kind else { continue };
            if !holds(v, &none) {
                continue;
            }
            let (Ok(b), Ok(k)) = (self.eval(base, env), self.eval(index, env)) else { continue };
            let key_set = match &k {
                V::Res(_, s) => self.set_text(s, 0),
                other => self.set_text(other, 0),
            };
            let (read, key) = (quoted(side), quoted(index));
            let rules: Vec<V> = match &b {
                V::Struct(sv) => sv
                    .pieces
                    .iter()
                    .filter_map(|p| match p {
                        Piece::Rule(r) => Some(r.names.clone()),
                        _ => None,
                    })
                    .collect(),
                _ => vec![],
            };
            let mut e = Error::new(
                "E-NO-FIELD",
                err.at,
                format!("{read} may be `None`, which `{}` cannot work on", op.text()),
            );
            if rules.is_empty() {
                e = e
                    .with_because(format!("{key} may be any of `{key_set}`, and a position no member is at gives `None` (section 4)"))
                    .with_help(format!("narrow {key} to the positions there are, or give another value with `or`"));
            } else {
                let keys = self.set_text(&V::union(rules), 0);
                e = e
                    .with_because(format!(
                        "{key} may be any of `{key_set}`, the rules of {} are about the keys in `{keys}`, and a key no rule is about gives `None` (Members at a key)",
                        quoted(base)
                    ))
                    .with_help(format!(
                        "narrow {key} to the rule's keys (in a `match` on a name, each arm sees that name without what the arms above it took), or give another value with `or`"
                    ));
            }
            return e;
        }
        err
    }

    /// The known operands of the operation `t` that the program wrote as names of its own
    /// definitions, recorded by those names (`Cx::operand_names`): a definition's name
    /// (`limit`), a field of one (`cal.offset`), a member at a written position
    /// (`calibration_0`), or an operation on two such names that is itself known
    /// (`gain * volts_per_count`). A field of the struct being worked out is not one: it is
    /// whatever that struct is given, named where it is given.
    fn name_operands(&mut self, t: TermId, sides: &[(&Box<ast::Expr>, V); 2], env: &Env) {
        use ast::ExprKind as K;
        // whether a name is the program's definition here (no struct or arm around it makes it)
        fn global(n: &str, env: &Env) -> bool {
            let mut cur = Some(env.clone());
            while let Some(e) = cur {
                match &e.frame {
                    Frame::File | Frame::Scope(_) => return true,
                    Frame::Library => return false,
                    Frame::Struct { group, .. } | Frame::Slots { group, .. }
                        if group.names.borrow().contains(n) || super::strict::every_struct().contains(n) =>
                    {
                        return false;
                    }
                    Frame::Refined(r) if r.contains(n) => return false,
                    Frame::Local(m) if m.contains_key(&graph_syntax::book::Sym::of(n)) => return false,
                    Frame::Member { name, .. } if name == n => return false,
                    _ => {}
                }
                cur = e.parent.clone();
            }
            false
        }
        fn path(e: &ast::Expr, env: &Env, leaf: bool) -> Option<String> {
            match &e.kind {
                K::Name(n) if global(&n.name, env) => Some(n.name.to_string()),
                K::Field { base, name } => {
                    Some(format!("{}.{}", path(base, env, true)?, name.name))
                }
                K::Index { base, index } => match &index.kind {
                    K::Number(n)
                        if n.suffix.is_none()
                            && n.text.bytes().all(|b| b.is_ascii_digit() || b == b'_') =>
                    {
                        let digits: String = n.text.chars().filter(|c| *c != '_').collect();
                        let digits = digits.trim_start_matches('0');
                        let digits = if digits.is_empty() { "0" } else { digits };
                        Some(format!("{}_{}", path(base, env, true)?, digits))
                    }
                    _ => None,
                },
                K::Binary { left, right, .. } if leaf => Some(format!(
                    "{} {}",
                    path(left, env, false)?,
                    path(right, env, false)?
                )),
                _ => None,
            }
        }
        let path = |e: &ast::Expr| path(e, env, true);
        fn same(a: &Value, b: &Value) -> bool {
            match (a, b) {
                (Value::Num(x), Value::Num(y)) => x == y,
                (Value::F64(x), Value::F64(y)) => x.to_bits() == y.to_bits(),
                (Value::F32(x), Value::F32(y)) => x.to_bits() == y.to_bits(),
                (Value::Num(x), Value::F64(y)) | (Value::F64(y), Value::Num(x)) => {
                    crate::value::rat_to_f64(x).to_bits() == y.to_bits()
                }
                (Value::Str(x), Value::Str(y)) => x == y,
                _ => false,
            }
        }
        let Term::Prim(_, args) = self.cx.terms[t as usize].clone() else {
            return;
        };
        for (i, x) in args.iter().enumerate() {
            let Term::Const(c) = &self.cx.terms[*x as usize] else {
                continue;
            };
            let named = sides.iter().find_map(|(e, v)| match v {
                V::Val(v) if same(v, c) => path(e),
                _ => None,
            });
            if let Some(n) = named {
                self.cx.operand_names.entry((t, i as u8)).or_insert(n);
            }
        }
    }

    /// `[a, b, ..rest]`, flattened when the rest is a list kept as members.
    pub fn make_list(&mut self, mut items: Vec<V>, tail: Option<V>) -> V {
        // `[a, ..r]` with `r` a list: its rest is `r` itself, the same value, so what is
        // known about `r` (the sets it was found in) is known about the rest
        let rest_is = match (&tail, items.len()) {
            (Some(V::List(l)), 1) => Some(l.clone()),
            _ => None,
        };
        let tail = match tail {
            Some(V::List(l)) => {
                items.extend(l.items.iter().cloned());
                l.tail.clone()
            }
            other => other,
        };
        let list = Rc::new(ListV { items, tail, known: Default::default() });
        if let Some(r) = rest_is {
            self.rests
                .insert(Rc::as_ptr(&list) as usize, (Weakly::List(Rc::downgrade(&list)), r));
            let mut mark = self.cache_marks[2];
            prune_dead(&mut self.rests, |(k, _)| k.alive(), &mut mark);
            self.cache_marks[2] = mark;
        }
        V::List(list)
    }

    // ------------------------------------------------------------------ structs

    /// The literal `e` (kept once made). `env` is the scope around its braces, which tells a
    /// name the left of a statement reads from one it makes (`resolve_left`).
    pub fn lit(&mut self, e: &ast::Expr, entries: &[ast::Entry], env: &Env) -> R<Rc<Lit>> {
        let key = e as *const ast::Expr as usize;
        if let Some(l) = self.lits.get(&key) {
            return Ok(l.clone());
        }
        // the names the braces' statements write on their own
        let own: BTreeSet<String> = entries
            .iter()
            .filter_map(|en| match en {
                ast::Entry::Statement(s) => s.left.as_name().map(|n| n.name.to_string()),
                _ => None,
            })
            .collect();
        let mut lit = Lit {
            key,
            stmts: vec![],
            conds: vec![],
            copies: vec![],
            rules: vec![],
            whole: vec![],
            whole_at: 0,
            written: Rc::new(BTreeSet::new()),
            line: line_of(e.span),
            place_id: Default::default(),
            shape: Shape::default(),
            syms: Default::default(),
        };
        for en in entries {
            match en {
                // a statement about a member that is the struct itself (`self: X`) says it of
                // the struct (`owners.rs`)
                // (and so is one about `fields`, the braces' fields seen as entries: what it
                // says, its entries as fields, `entries.rs`)
                ast::Entry::Statement(s) if s.left.as_name().is_some_and(|n| self.owners.itself.contains(n.name.as_str()) || n.name == super::entries::FIELDS) => {
                    if lit.whole.is_empty() {
                        lit.whole_at = lit.stmts.len();
                    }
                    lit.whole.push(s.clone());
                }
                ast::Entry::Statement(s) => match &s.left {
                    ast::Left::Pattern(p) => {
                        let p = self.resolve_left(p, &own, &super::matching::Around::Env(env))?;
                        for n in p.names() {
                            Rc::make_mut(&mut lit.written).insert(n.name.to_string());
                        }
                        // (a statement whose left is one name is kept as it is written, shared:
                        // only a left a pattern names something around in is made anew)
                        if matches!(&s.left, ast::Left::Pattern(q) if matches!(q.kind, ast::PatternKind::Name(_))) {
                            lit.stmts.push(s.clone());
                        } else {
                            let mut s = (**s).clone();
                            s.left = ast::Left::Pattern(p);
                            lit.stmts.push(Rc::new(s));
                        }
                    }
                    ast::Left::Condition(_) => lit.conds.push(s.clone()),
                },
                ast::Entry::Copy { from, .. } => lit.copies.push(from.clone()),
                ast::Entry::Rule(r) => lit.rules.push(r.clone()),
            }
        }
        // a field whose statement reads its own name, where a name of that spelling is outside
        // the braces: it reads itself (book, "Where a name is looked for"), most likely meant
        // as the one outside (`{ editing: editing == n }`)
        {
            for s in &lit.stmts {
                let Some(n) = s.left.as_name() else { continue };
                // (written plainly: `^name` is the outer one)
                let mut plain = false;
                s.right.each(&mut |x| plain |= matches!(&x.kind, ast::ExprKind::Name(m) if m.name == n.name));
                if !plain || !super::strict::expr_uses(&s.right, &n.name) || !self.in_own_text(n.span) {
                    continue;
                }
                if matches!(self.meaning(n, env, 0), Meaning::Outside) {
                    continue;
                }
                self.warn(
                    super::Error::new(
                        "W-READS-ITSELF",
                        n.span,
                        format!("`{0}` is read in its own statement, where it is this field itself, not the `{0}` outside these braces", n.name),
                    )
                    .with_because("inside braces a name finds the nearest field of that spelling, the one being written included")
                    .with_help(format!("write `^{0}` for the `{0}` outside, or give the field another name", n.name)),
                );
            }
        }
        lit.shape = Shape::of(&lit.stmts);
        lit.syms = Rc::new(SymSet::of_names(lit.written.iter()));
        let l = Rc::new(lit);
        self.lits.insert(key, l.clone());
        Ok(l)
    }

    pub fn make_struct(
        &mut self,
        e: &ast::Expr,
        entries: &[ast::Entry],
        env: &Env,
        group: Option<Rc<Group>>,
    ) -> R<V> {
        self.make_struct_on(e, entries, env, group, None).map(|(v, _)| v)
    }

    /// `make_struct`, and with `on` (a definition `d` written left of these braces, `d: {
    /// … }`, the left as written, and the place of the `:`): when the meet of `d` with the
    /// braces is `d`'s pieces then the braces' piece, as `refine` makes it (`joins_braces`),
    /// that meet is made at once, with no struct of the braces alone and nothing of the
    /// long way of `meet` asked (DESIGN_OPTIMIZER §12.3, C). The second value says whether
    /// it was: otherwise the value is the braces, for the caller to meet with `d`.
    pub(crate) fn make_struct_on(
        &mut self,
        e: &ast::Expr,
        entries: &[ast::Entry],
        env: &Env,
        group: Option<Rc<Group>>,
        on: Option<(&Rc<StructV>, &ast::Expr, Span)>,
    ) -> R<(V, bool)> {
        let lit = self.lit(e, entries, env)?;
        let group = group.unwrap_or_default();
        // (rules alone in braces that are a piece of the struct around, `self[k: …]: …`, read
        // the struct's names, `whole`)
        let rules_beside = std::mem::take(&mut self.rules_beside);
        // a field a struct writes meets what the sets it is in say of it (a list's `sum` is
        // `List`'s too), as any two statements do (OPEN_QUESTIONS 129): no name is kept back
        {
            // (the literal's own names, shared, while no other piece adds to them)
            let empty = group.names.borrow().is_empty();
            if empty {
                group.set_names(lit.written.clone(), lit.syms.clone());
            } else if !lit.written.iter().all(|n| group.names.borrow().contains(n)) {
                for n in lit.written.iter() {
                    group.add_name(n);
                }
            }
        }
        group.copied.borrow_mut().retain(|n, _| !lit.written.contains(n));
        if super::literals::file_of(env) == Some(0) && self.unused.own_keys.insert(lit.key) {
            self.unused.own.push((lit.clone(), e.span));
        }
        // (made as long as it will be most often: braces that copy nothing are one piece)
        let mut pieces = Vec::with_capacity(if lit.copies.is_empty() { 1 } else { 4 });
        let lit_rc = lit.clone();
        // a copy keeps the place of what it copies (book, "Identity"), and so its ids
        let mut copied_place = None;
        let mut copied_struct = None;
        for (k, c) in lit_rc.copies.iter().enumerate() {
            let from = self.eval(c, env)?;
            let from = match from {
                V::Lazy(i) => self.resolve_lazy(i)?.unwrap_or(V::Lazy(i)),
                other => other,
            };
            let sv = match from {
                V::Struct(sv) => sv,
                V::Never => {
                    return self.empty_needed(c.span, "`..` copies a struct, and this set is empty")
                }
                // a number, a text, a Bool or a tag is not a struct (section 10): it has no
                // fields to copy (section 3: "`..name` copies every field of that struct")
                V::Val(_) => {
                    return err(
                        "E-NO-FIELD",
                        c.span,
                        "`..` copies the fields of a struct, and this value is not a struct",
                    )
                }
                _ => {
                    return unsupported(
                        c.span,
                        "`..` in braces copying something that is not a struct",
                    )
                }
            };
            if lit_rc.copies.len() == 1 {
                copied_place = Some(self.place_of(&sv));
                copied_struct = Some(sv.clone());
            }
            // the fields whose statements the copy would work out to what they are in `sv`
            // already: kept as given values, not worked out again in their scopes
            let settled = self.settled_fields(&sv, &lit.written);
            // (each given where the first piece that writes it was, in the order it writes
            // them: the copy's fields are in the order they were, `events.rs`, `field_order`;
            // a literal's statements written after one about the struct itself, after the
            // pieces that statement gave, up to the next literal)
            let mut placed = vec![false; settled.len()];
            let mut after: Vec<usize> = Vec::new();
            let place = |i: usize, placed: &mut Vec<bool>, pieces: &mut Vec<Piece>| {
                if !placed[i] {
                    placed[i] = true;
                    pieces.push(Piece::Given { name: graph_syntax::book::Sym::new(&settled[i].0), val: settled[i].1.clone() });
                }
            };
            for p in &sv.pieces {
                match p {
                    Piece::Lit {
                        lit: l2,
                        skip,
                        env: e2,
                        group: g2,
                        ..
                    } => {
                        for i in after.drain(..) {
                            place(i, &mut placed, &mut pieces);
                        }
                        if placed.iter().any(|p| !p) {
                            for (k, st) in l2.stmts.iter().enumerate() {
                                let Some(n) = st.left.as_name() else { continue };
                                if skip.contains(n.name.as_str()) {
                                    continue;
                                }
                                if let Some(i) = settled.iter().position(|(s, _)| *s == n.name) {
                                    if !l2.whole.is_empty() && k >= l2.whole_at {
                                        if !after.contains(&i) {
                                            after.push(i);
                                        }
                                    } else {
                                        place(i, &mut placed, &mut pieces);
                                    }
                                }
                            }
                        }
                        // `..` copies every statement, conditions included (OPEN_QUESTIONS 5): a
                        // copied piece keeps the scope it was written in, so the copied
                        // struct's field names mean the new struct's fields and every other
                        // name keeps its meaning
                        let mut s2: BTreeSet<String> = (**skip).clone();
                        s2.extend(lit.written.iter().cloned());
                        if !top_level(e2) {
                            s2.extend(settled.iter().map(|(n, _)| n.clone()));
                        }
                        // (a piece that says nothing more: its scope is not kept)
                        if !settled.is_empty() && !top_level(e2) && l2.conds.is_empty() && l2.copies.is_empty() && l2.written.iter().all(|n| s2.contains(n)) {
                            continue;
                        }
                        // (a program kept for a run of events: a piece whose every field the
                        // copy replaces, and that says nothing else, is left out, so a copy of
                        // a copy, `before` of `before`, is no bigger than the first, `vol.rs`)
                        if self.vol_on() && l2.conds.is_empty() && l2.written.iter().all(|n| s2.contains(n)) {
                            continue;
                        }
                        pieces.push(Piece::Lit {
                            lit: l2.clone(),
                            skip: Rc::new(s2),
                            env: e2.clone(),
                            group: g2.clone(),
                            copied: true,
                        });
                    }
                    Piece::Given { name, val } => {
                        match settled.iter().position(|(n, _)| n == name) {
                            Some(i) if !after.contains(&i) => place(i, &mut placed, &mut pieces),
                            Some(_) => {}
                            None if !lit.written.contains(name.as_str()) => pieces.push(Piece::Given {
                                name: name.clone(),
                                val: val.clone(),
                            }),
                            None => {}
                        }
                    }
                    Piece::Provided { name, op } => {
                        if !lit.written.contains(name.as_str()) {
                            pieces.push(Piece::Provided {
                                name: name.clone(),
                                op: *op,
                            });
                        }
                    }
                    Piece::Later { name, .. } => {
                        match settled.iter().position(|(n, _)| n == name) {
                            Some(i) if !after.contains(&i) => place(i, &mut placed, &mut pieces),
                            Some(_) => {}
                            None if !lit.written.contains(name.as_str()) => pieces.push(p.clone()),
                            None => {}
                        }
                    }
                    Piece::Rule(r) => pieces.push(Piece::Rule(r.clone())),
                }
            }
            for i in after.drain(..) {
                place(i, &mut placed, &mut pieces);
            }
            for (i, (name, val)) in settled.iter().enumerate() {
                if !placed[i] {
                    pieces.push(Piece::Given { name: graph_syntax::book::Sym::new(&name), val: val.clone() });
                }
            }
            // the copied fields are names of the braces, except one of the spelling of the
            // name written after `..`: that name keeps the meaning it has outside them, so
            // `{ ..before, total: before.total + 1 }` reads the value copied (OPEN_QUESTIONS 101)
            let root = c.root_name().map(|n| n.name.as_str());
            // (and a member every struct has, written there, is not one of the copy's: `{
            // ..self, … }` reads the value copied as `self`)
            if let Some(r) = root {
                if self.owners.every_has(r) && !group.kept_out.borrow().iter().any(|k| k == r) {
                    group.kept_out.borrow_mut().push(r.to_string());
                }
            }
            for f in sv.fields() {
                if Some(f.as_str()) == root && !lit.written.contains(&f) {
                    continue;
                }
                if group.add_name(&f) {
                    group.copied.borrow_mut().insert(f, (lit_rc.clone(), k));
                }
            }
        }
        // the rules written in the braces (`[key]: value`), each a piece of its own; braces of
        // rules alone are those rules
        let only_rules = !lit.rules.is_empty() && lit.stmts.is_empty() && lit.conds.is_empty() && lit.copies.is_empty();
        if !lit.rules.is_empty() {
            let beside = !only_rules || rules_beside;
            for r in lit.rules.clone() {
                // one entry at a key written out, whose value reads no name (`self["u1"]:
                // "Ann"`, `x_attrs["my-flag"]: "on"`): kept as an entry by its key, as a walk
                // keeps its entries, worked out where it is read (OPEN_QUESTIONS 159)
                if let Some(name) = super::entries::literal_entry(&r) {
                    pieces.push(Piece::Later {
                        name: graph_syntax::book::Sym::from(name),
                        expr: AstRef(&r.value as *const ast::Expr),
                        env: env.clone(),
                        open: self.rule_sets_open.len(),
                    });
                    continue;
                }
                let whole = beside.then(|| group.clone());
                let rule = self.rule_of(&r, env, whole)?;
                pieces.push(Piece::Rule(rule));
            }
        }
        if !only_rules {
            pieces.push(Piece::Lit {
                lit,
                skip: Rc::new(BTreeSet::new()),
                env: env.clone(),
                group: group.clone(),
                copied: false,
            });
        }
        if let Some((d, left, at)) = on {
            if pieces.len() == 1 && lit_rc.whole.is_empty() && lit_rc.copies.is_empty() && lit_rc.rules.is_empty() && self.joins_braces(d, &lit_rc)? {
                return self.def_with_braces(d, pieces, left, at).map(|v| (v, true));
            }
        }
        let made = StructV::new(pieces, None, &self.made);
        *made.place.borrow_mut() = copied_place;
        // a value the event runtime runs, one step ago: as it was then (`inputs.rs`)
        if let (Some(c), Some(true)) = (&copied_struct, self.ins.as_ref().map(|i| !i.pasts.is_empty() || i.finding.is_some())) {
            if let Some(was) = self.as_it_was(&made, c, &lit_rc.written)? {
                return Ok((was, false));
            }
        }
        if lit_rc.whole.is_empty() {
            return Ok((V::Struct(made), false));
        }
        // what the braces say of a member that is the struct itself (`self: X`) they say of the
        // struct: `X` is one more piece of it, its braces read inside these, with the same
        // value (`Group::around`; `owners.rs`)
        let mut v = V::Struct(made);
        // the choices a walk on `self` makes as the program runs (`[k, v]` pairs from Rust): on
        // one side the braces' struct, on the other the failure (`NotUnique`), put around the
        // struct once every statement about it is met
        let mut failing: Vec<(TermId, V, bool)> = Vec::new();
        for st in &lit_rc.whole {
            let inner = Rc::new(Group::default());
            *inner.around.borrow_mut() = Some(group.clone());
            self.rules_beside = matches!(st.right.kind, ast::ExprKind::Struct { .. });
            let x = self.eval_def(&st.right, env, &inner);
            self.rules_beside = false;
            let mut x = x?;
            if st.left.as_name().is_some_and(|n| n.name == super::entries::FIELDS) {
                x = self.entries_as_fields(x, st.span)?;
            }
            // braces whose walk gives a key two values are that failure, `NotUnique`, as the
            // walk after a name is (OPEN_QUESTIONS 155 (b), 159)
            if let V::Val(t @ Value::Tag(..)) = &x {
                if matches!(st.right.kind, ast::ExprKind::StructFor(_)) && self.is_failure_tag(t, st.span)? {
                    return Ok((x, false));
                }
            }
            // and so are they where the pairs arrive while the program runs: the walk is the
            // map where no key comes with two values and `NotUnique` where one does, and the
            // braces are their struct on the one side and `NotUnique` on the other
            if matches!(st.right.kind, ast::ExprKind::StructFor(_)) {
                if let V::Choice(c, a, b) = &x {
                    let (c, a, b) = (*c, (**a).clone(), (**b).clone());
                    let fails = |ev: &mut Ev, s: &V| -> R<bool> {
                        match s {
                            V::Val(t @ Value::Tag(..)) => ev.is_failure_tag(t, st.span),
                            _ => Ok(false),
                        }
                    };
                    if fails(self, &b)? {
                        failing.push((c, b, false));
                        x = a;
                    } else if fails(self, &a)? {
                        failing.push((c, a, true));
                        x = b;
                    }
                }
            }
            let left = self.key_of(None, "`{ … }`");
            let right = self.quoted_of(&st.right);
            v = self.refine_named(v, x, st.span, |_| (left, right, false))?;
        }
        for (c, fail, fails_where_c) in failing.into_iter().rev() {
            v = if fails_where_c { self.choice(c, fail, v) } else { self.choice(c, v, fail) };
        }
        Ok((v, false))
    }

    /// Whether `d: { … }`, `d` a struct and the braces the one literal `lit` (no copy, rule
    /// or `self`), is met by `refine` as `d`'s pieces then the braces' piece, with no check
    /// of the long way of `meet` (`meet_inner`) deciding otherwise: neither side a template
    /// nor a set that writes `has` (`setkinds.rs`), `d` no set of lists (`listsets.rs`,
    /// `classify`), the braces saying something, no piece of `d` the braces' own, and
    /// nothing read from an export, a host or the event runtime.
    pub(crate) fn joins_braces(&mut self, d: &Rc<StructV>, lit: &Rc<Lit>) -> R<bool> {
        if self.export_reads.is_some() || self.ins.is_some() || self.vol_on() || self.for_rust {
            return Ok(false);
        }
        if d.pieces.is_empty() || d.inst.get().is_some() || !d.refines.borrow().is_empty() {
            return Ok(false);
        }
        if lit.stmts.is_empty() && lit.conds.is_empty() {
            return Ok(false);
        }
        if lit.written.contains("has") || super::opfields::written_field(d, "has") || super::templates::is_template(d) {
            return Ok(false);
        }
        // (`d` says nothing the braces do not: `meet_inner` gives the braces as they are)
        let says_nothing = d.pieces.iter().all(|p| match p {
            Piece::Lit { lit, .. } => lit.stmts.is_empty() && lit.conds.is_empty() && lit.copies.is_empty(),
            _ => false,
        });
        if says_nothing || d.pieces.iter().any(|p| matches!(p, Piece::Lit { lit: l, .. } if l.key == lit.key)) {
            return Ok(false);
        }
        if d.only_field("len") || self.struct_is_list(d)? {
            return Ok(false);
        }
        Ok(true)
    }

    /// `d: { … }` met as `refine` meets them when `joins_braces` holds: `d`'s pieces, then
    /// `braces` (the braces' one piece), with the `:` kept (`StructV::refines`). One step of
    /// the budget, as the meet's.
    pub(crate) fn def_with_braces(&mut self, d: &Rc<StructV>, braces: Vec<Piece>, left: &ast::Expr, span: Span) -> R<V> {
        self.spend_step(span)?;
        let left_q = self.quoted_of(left);
        self.note_refine_pieces(&left_q, d, &braces);
        let mid = d.pieces.len();
        let mut pieces = Vec::with_capacity(mid + braces.len());
        pieces.extend(d.pieces.iter().cloned());
        pieces.extend(braces);
        let end = pieces.len();
        let m = StructV::new(pieces, None, &self.made);
        if let Some(p) = self.thing_place(d) {
            *m.place.borrow_mut() = Some(p);
        }
        let right = self.key_of(None, "`{ … }`");
        let mut refines = m.refines.borrow_mut();
        refines.reserve_exact(1);
        refines.push(super::val::Refine { start: 0, mid, end, left: left_q, at: span, braces: true, right });
        drop(refines);
        Ok(V::Struct(m))
    }

    /// The fields of `sv` that a copy of it (`{ ..sv, … }` writing `written`) has with the
    /// same value as `sv`, each with that value. A field's statements are worked out in the
    /// copy in the same scopes as in `sv` (a copy keeps the place of what it copies, and so its
    /// ids); they give what they gave in `sv` when every field of the struct they read is one
    /// of these too (none the copy writes). Only fields `sv` has worked out already and kept for
    /// every way to read (a value kept for every way but Rust's, read so, says so,
    /// `rust_tests`), and none when a piece has conditions or a rule that is not written at the
    /// top or reads the value it is about, or a statement reads a member every struct has
    /// (`self`, the whole value). The copy does not work them out again, and
    /// does not keep the scopes of pieces whose every field is so (`collect.rs`).
    pub(crate) fn settled_fields(&mut self, sv: &Rc<StructV>, written: &BTreeSet<String>) -> Vec<(String, V)> {
        self.settled_fields_with(sv, &|n| written.contains(n), written)
    }

    /// `settled_fields`, the struct made having the fields `other` says it has too, none of
    /// which is as in `sv` but where `sv`'s are `replaced` (the meet of two structs, `sets.rs`:
    /// a field the other side writes is met with what it says, and may differ).
    pub(crate) fn settled_fields_with(
        &mut self,
        sv: &Rc<StructV>,
        other: &dyn Fn(&str) -> bool,
        replaced: &BTreeSet<String>,
    ) -> Vec<(String, V)> {
        // (in the plain way of working out values, and in a program kept for a run of events,
        // whose values of an earlier round are that round's: a field worked out again in a
        // later round would read that round's names, OPEN_QUESTIONS 132, `vol.rs`)
        if !self.settles_copies() {
            return Vec::new();
        }
        let src = sv.twin.borrow().clone().unwrap_or_else(|| sv.clone());
        let Ok(memo) = src.memo.try_borrow() else {
            return Vec::new();
        };
        if memo.is_empty() {
            return Vec::new();
        }
        let own = |n: &String| sv.has(n) || other(n);
        // (the members every struct has, `self`: the copy's are its own, `owners.rs`)
        let whole: Vec<String> = self.owners.every.iter().cloned().collect();
        // each field's statements, and whether a piece written in a place says something of it
        let mut stmts: BTreeMap<String, (Vec<Rc<ast::Statement>>, bool)> = BTreeMap::new();
        for p in &sv.pieces {
            match p {
                Piece::Lit { lit, skip, env, .. } => {
                    // (a definition written at the top is kept as it is: it is seen from a
                    // scope that never goes, and what it says is how a value of it is known;
                    // what its statements read is still what the field's value depends on)
                    let top = top_level(env);
                    if !lit.conds.is_empty() && !top {
                        return Vec::new();
                    }
                    for st in &lit.stmts {
                        let Some(n) = st.left.as_name() else {
                            if top {
                                continue;
                            }
                            return Vec::new();
                        };
                        if !skip.contains(n.name.as_str()) {
                            let e = stmts.entry(n.name.to_string()).or_default();
                            e.0.push(st.clone());
                            e.1 |= !top;
                        }
                    }
                }
                // a rule written at the top that does not read the value it is about (no `b`
                // of `b[k: …]: … b.limit …`) says of each field what it
                // says in the copy too: what the field kept is already what it says. Another
                // works out what it says in a scope that may be gone, or from fields the copy
                // changes.
                Piece::Rule(r) if r.whole.is_none() && top_level(&r.env) => {}
                Piece::Rule(_) => return Vec::new(),
                Piece::Given { .. } | Piece::Later { .. } | Piece::Provided { .. } => {}
            }
        }
        // each field kept, with the fields of the struct its statements read
        let mut cand: BTreeMap<String, (V, bool, Vec<String>)> = BTreeMap::new();
        'fields: for (f, (sts, placed)) in &stmts {
            if replaced.contains(f) || !placed {
                continue;
            }
            let (val, rust) = match memo.get(f.as_str()) {
                Some(Slot::Done(v)) => (v.clone(), false),
                _ if self.for_rust => continue,
                _ => match memo.get(format!("\u{6}{f}").as_str()) {
                    Some(Slot::Done(v)) => (v.clone(), true),
                    _ => continue,
                },
            };
            // (one value, known: a set of many, or a value seen through the struct's own term,
            // is the struct's and is worked out again for the one made)
            if !settled_value(&val) {
                continue;
            }
            let mut reads = Vec::new();
            for st in sts {
                let free = self.stmt_free(st);
                for n in free.iter() {
                    if whole.contains(n) {
                        continue 'fields;
                    }
                    if own(n) {
                        reads.push(n.clone());
                    }
                }
            }
            cand.insert(f.clone(), (val, rust, reads));
        }
        // those whose reads are all kept so, and none the made struct may have otherwise
        loop {
            let gone: Vec<String> = cand
                .iter()
                .filter(|(_, (_, _, reads))| reads.iter().any(|r| other(r) || !cand.contains_key(r)))
                .map(|(f, _)| f.clone())
                .collect();
            if gone.is_empty() {
                break;
            }
            for f in gone {
                cand.remove(&f);
            }
        }
        if cand.values().any(|(_, rust, _)| *rust) {
            self.rust_tests += 1;
        }
        cand.into_iter().map(|(f, (v, _, _))| (f, v)).collect()
    }

    /// The names a statement reads that its own patterns do not make (`strict.rs`), kept for
    /// each statement of the source.
    /// The names an expression of the source reads freely (`strict::free_names`), worked out
    /// once for each: asked each time a `match` is worked out of each of its arms.
    pub(crate) fn expr_free(&self, e: &ast::Expr) -> Rc<BTreeSet<String>> {
        let at = e.span.byte_range();
        let k = (e as *const ast::Expr as usize, at.start, at.end);
        if let Some(f) = self.expr_free.borrow().get(&k) {
            return f.clone();
        }
        let free = Rc::new(super::strict::free_names(e));
        self.expr_free.borrow_mut().insert(k, free.clone());
        free
    }

    fn stmt_free(&self, st: &Rc<ast::Statement>) -> Rc<BTreeSet<String>> {
        let k = Rc::as_ptr(st) as usize;
        if let Some(f) = self.stmt_free.borrow().get(&k) {
            return f.clone();
        }
        let mut free = BTreeSet::new();
        super::strict::free_in_stmt(st, &BTreeSet::new(), &mut free);
        let free = Rc::new(free);
        self.stmt_free.borrow_mut().insert(k, free.clone());
        free
    }

    /// The term standing for a struct not known when compiling.
    pub fn inst(&mut self, sv: &StructV) -> TermId {
        if let Some(t) = sv.inst.get() {
            return t;
        }
        let t = self.fresh_sym(crate::types::any());
        sv.inst.set(Some(t));
        if let Some(er) = &mut self.export_reads {
            er.made_insts.push(t);
        }
        t
    }

    pub fn fresh_sym(&mut self, d: Rc<Desc>) -> TermId {
        self.cx.next_sym += 1;
        let n = self.cx.next_sym;
        self.cx.term(Term::Sym(n), d)
    }

    pub fn origin_term(&mut self, o: &Origin, d: Rc<Desc>) -> TermId {
        match o {
            // (a member at a position of a list: read where the list is made from, when it
            // is made by a `for`)
            Origin::Field(t, k) if k.as_num().is_some() && matches!(&*self.cx.term_desc[*t as usize], Desc::VecT(..)) => {
                self.cx.position_term(*t, k, d)
            }
            Origin::Field(t, k) => self.cx.term(Term::Field(*t, k.clone()), d),
            Origin::Sym => self.fresh_sym(d),
        }
    }

    /// One member of the set `s`, standing for a value not known: the value of a field
    /// given as a set, or something a set is used as where a value is needed.
    pub fn make_member(&mut self, s: V, o: Origin) -> R<V> {
        // a name of the file an exported struct reads, made a member of a struct made where
        // it is read (`{ text: "{}", with: [code] }` of `f"{code}"`): a value needed, as in
        // `need`, so the struct's field of that name
        if let Some(i) = self.export_read_of(&s) {
            if self.anonymous(&o) {
                let er = self.export_reads.as_mut().unwrap();
                let (orig, through) = (er.sets.iter().find(|x| x.1 == i).unwrap().3.clone(), er.through.clone());
                let name = self.defs[i].name.clone();
                let er = self.export_reads.as_mut().unwrap();
                if !er.unlisted.iter().any(|x| x.0 == name && x.1 == through) {
                    er.unlisted.push((name.clone(), through, Span::call_site()));
                }
                let inst = er.inst;
                return self.make_member(orig, Origin::Field(inst, Value::kw(&name)));
            }
        }
        Ok(match s {
            // a set of maps (a definition: its term a symbol of its own): this value's map,
            // read from where it is
            V::Map(m) if matches!(self.cx.terms[m.term as usize], Term::Sym(_)) => {
                let d = self.cx.term_desc[m.term as usize].clone();
                let t = self.origin_term(&o, d);
                V::Map(Rc::new(super::maps::MapV {
                    term: t,
                    key: m.key.clone(),
                    value: m.value.clone(),
                    known: m.known.clone(),
                }))
            }
            V::Union(alts) if alts.iter().any(|a| matches!(a, V::Map(_))) => {
                let mut out = Vec::new();
                for a in alts.iter() {
                    out.push(self.make_member(a.clone(), o.clone())?);
                }
                V::union(out)
            }
            V::Val(_) | V::Res(..) | V::Choice(..) | V::Guarded(..) | V::Never | V::Map(_) => s,
            // a set that mentions itself, met again inside its own member: that part is a
            // member of the set, said by its name (unfolding it again would not end)
            V::Lazy(i) if self.expanding.contains(&i) => {
                let t = self.origin_term(&o, crate::types::any());
                V::Res(t, Rc::new(V::Lazy(i)))
            }
            V::Lazy(i) => match self.resolve_lazy(i)? {
                Some(v) => {
                    self.expanding.push(i);
                    let r = self.make_member(v, o);
                    self.expanding.pop();
                    r?
                }
                None => {
                    let t = self.origin_term(&o, crate::types::any());
                    V::Res(t, Rc::new(V::Lazy(i)))
                }
            },
            // a struct that is only a rule, as a value not known: a map of the names that
            // arrive (`rules.rs`); a rule that mentions itself stays a struct
            V::Struct(sv)
                if sv.inst.get().is_none()
                    && super::rules::rule_only(&sv).is_some()
                    && self.rule_map_sets(&sv)?.is_some() =>
            {
                let d = self.to_desc(&V::Struct(sv.clone()));
                let t = self.origin_term(&o, d);
                self.view(t, V::Struct(sv))?
            }
            // a narrowing of the library's `List` (`List`, `NonEmpty`, `List: { len: 3 }`): a
            // list kept by the list store, as any set of lists is (below)
            V::Struct(sv) if sv.inst.get().is_none() && self.struct_is_list(&sv)? && !matches!(self.as_list_set(V::Struct(sv.clone()))?, V::Struct(_)) => {
                let s = self.as_list_set(V::Struct(sv))?;
                let d = self.to_desc(&s);
                let t = self.origin_term(&o, d);
                self.view(t, s)?
            }
            V::Struct(sv) => {
                if sv.inst.get().is_some() {
                    V::Struct(sv)
                } else {
                    let t = self.origin_term(&o, crate::types::any());
                    V::Struct(StructV::new(sv.pieces.clone(), Some(t), &self.made))
                }
            }
            _ => {
                // a list in `List` is kept by the list store, which answers its `len`
                // (section 10, "Stores"): it is not unfolded one `rest` at a time
                // a list of events nobody narrows is an input the event runtime narrows
                let events = self.events_listed(&s)?.is_some();
                let s = match self.every_list(&s)? {
                    Some(ls) => ls,
                    None => s,
                };
                let d = self.to_desc(&s);
                let t = self.origin_term(&o, d);
                if events {
                    self.input_terms.insert(t);
                }
                self.view(t, s)?
            }
        })
    }

    /// A value not known, `t`, seen through the set it is in: a struct set gives a struct
    /// whose fields are read from `t`, a list set a list of its positions, a choice of
    /// structs the run-time choice of which one it is.
    pub fn view(&mut self, t: TermId, s: V) -> R<V> {
        Ok(match s {
            // a value of a set made with `in` from a list that arrives while the program
            // runs: the value would have to be tested against that list when it is given,
            // and that test is not built (seeing it only through the set the members are in
            // would let through a value that is not a member)
            V::Listed(l) if matches!(&l.list, V::Res(..)) && self.listed_tested => {
                self.listed_seen.push((t, l.clone()));
                return self.view(t, l.members.clone());
            }
            // (asked of the program alone, nothing runs: a member of the list's members)
            V::Listed(l) if matches!(&l.list, V::Res(..)) && !self.for_rust => {
                return self.view(t, l.members.clone());
            }
            V::Listed(l) if matches!(&l.list, V::Res(..)) => {
                return unsupported(
                    Span::call_site(),
                    "a value said to be `in` a list that arrives while the program runs (say the set the value is in, and ask `v is in xs` in a `match`)",
                )
            }
            // a value of a set made with `in`: one of its members
            V::Listed(l) => return self.view(t, l.members.clone()),
            // a struct that is only a rule, whose names arrive: a map whose names are the
            // rule's and whose values are what it says (section 7, "Rules")
            V::Struct(sv) if super::rules::rule_only(&sv).is_some() => {
                let Some((key, value)) = self.rule_map_sets(&sv)? else {
                    return Ok(V::Struct(StructV::new(sv.pieces.clone(), Some(t), &self.made)));
                };
                V::Map(Rc::new(super::maps::MapV {
                    term: t,
                    key,
                    value,
                    known: vec![],
                }))
            }
            V::Struct(sv) => V::Struct(StructV::new(sv.pieces.clone(), Some(t), &self.made)),
            V::List(l) => {
                let mut items = Vec::new();
                for (i, it) in l.items.iter().enumerate() {
                    items.push(
                        self.make_member(it.clone(), Origin::Field(t, Value::int(i as i64)))?,
                    );
                }
                let tail = match &l.tail {
                    // (after one member: the list's `rest`)
                    Some(tl) if l.items.len() == 1 => {
                        Some(self.make_member(tl.clone(), Origin::Field(t, Value::kw("rest")))?)
                    }
                    // (after more: the part of the list from there to its end, `xs[2..]`,
                    // never its `rest`, which is one member shorter only)
                    Some(tl) => {
                        let from = self.cx.const_term(Value::int(l.items.len() as i64));
                        let len = self.cx.len_term(t);
                        let tl = match self.every_list(tl)? {
                            Some(ls) => ls,
                            None => tl.clone(),
                        };
                        let d = self.to_desc(&tl);
                        let m = self.cx.term(Term::Prim(crate::cx::Op::List(crate::value::ListOp::Slice), vec![t, from, len]), d);
                        Some(self.view(m, tl)?)
                    }
                    None => None,
                };
                let nl = Rc::new(ListV { items, tail, known: Default::default() });
                if self.arrays.contains_key(&(Rc::as_ptr(&l) as usize)) {
                    self.arrays.insert(Rc::as_ptr(&nl) as usize, nl.clone());
                }
                V::List(nl)
            }
            // a set that mentions itself (`List`, a tree), met again inside one of its own
            // alternatives: that part is a member of the set, said by the set, not unfolded
            // again (unfolding it would not end). A list there is kept by the list store,
            // which answers its `len` (section 10, "Stores").
            V::Union(alts) if self.expanding_sets.contains(&(Rc::as_ptr(&alts) as usize)) => {
                let u = V::Union(alts);
                match self.every_list(&u)? {
                    Some(ls) => {
                        let d = self.to_desc(&ls);
                        let t2 = self.cx.term(Term::Cast(t), d);
                        V::Res(t2, Rc::new(ls))
                    }
                    None => V::Res(t, Rc::new(u)),
                }
            }
            // a value of one of some sets of lists (`[Int32; _] | [Str; _]`): which one it is,
            // asked as the program runs, and each a list of its own set. The empty list is in
            // each; it is seen as a list of the first.
            V::Union(alts)
                if alts.len() >= 2
                    && alts.iter().all(|a| {
                        matches!(a, V::ListSet(_))
                            || matches!(a, V::Inter(xs) if xs.iter().any(|x| matches!(x, V::ListSet(_))))
                            || super::listsets::layout_of(a).is_some_and(|l| l.bare() && l.group.len() == 1)
                    }) =>
            {
                let mut out: Option<V> = None;
                for (i, a) in alts.iter().enumerate().rev() {
                    let d = self.to_desc(a);
                    let ti = self.cx.term(Term::Cast(t), d.clone());
                    let m = V::Res(ti, Rc::new(a.clone()));
                    out = Some(match out {
                        None => m,
                        Some(rest) => {
                            let b = self.cx.d_bool.clone();
                            let c = self.cx.term(Term::TagIs(t, TagKey::Alt(i)), b);
                            self.cx.alt_descs.insert(c, d);
                            self.alt_sets.entry(c).or_insert_with(|| a.clone());
                            V::Choice(c, Rc::new(m), Rc::new(rest))
                        }
                    });
                }
                out.unwrap_or(V::Never)
            }
            V::Union(alts) if alts.iter().any(structural) => {
                let key = Rc::as_ptr(&alts) as usize;
                self.expanding_sets.push(key);
                let r = self.view_union(t, &alts);
                self.expanding_sets.pop();
                r?
            }
            other => V::Res(t, Rc::new(other)),
        })
    }

    /// `view` of a choice of struct sets: a choice, made as the program runs, of a view of
    /// each alternative.
    fn view_union(&mut self, t: TermId, alts: &Rc<Vec<V>>) -> R<V> {
        Ok({
            {
                let mut out: Option<V> = None;
                for (i, a) in alts.iter().enumerate().rev() {
                    let m = self.view_alt(t, a.clone())?;
                    out = Some(match out {
                        None => m,
                        Some(rest) => {
                            let b = self.cx.d_bool.clone();
                            let c = self.cx.term(Term::TagIs(t, TagKey::Alt(i)), b);
                            self.alt_sets.entry(c).or_insert_with(|| a.clone());
                            V::Choice(c, Rc::new(m), Rc::new(rest))
                        }
                    });
                }
                out.unwrap_or(V::Never)
            }
        })
    }

    fn view_alt(&mut self, t: TermId, a: V) -> R<V> {
        if structural(&a) {
            self.view(t, a)
        } else {
            Ok(V::Res(t, Rc::new(a)))
        }
    }

    /// Whether every field given to a struct where it is made (the fields of its literals that
    /// do not write `f`'s statements, `keys`) is known in kind: a known scalar, a struct, or a
    /// list whose members are written out, or a text. Such a struct combining with itself is
    /// worked out where it is (`html_part: { part: [x, y] }` inside a walk of a list that arrives: its
    /// shape is known, so the combining ends); one given a value that arrives (`fact & { n:
    /// m - 1 }`) is left for run time.
    ///
    /// The question is asked of `f` of `sv` before `f` is worked out, and reads the value's
    /// other fields, whose own question may read `f` again (a handler's `states` copies the
    /// value with fewer steps, and its `count` reads `states`): a field whose question is
    /// still being answered is not known in kind, so the struct is left for run time (a
    /// field that needs itself has no value, section 8; here the question is cut, not the
    /// value).
    fn kind_of_given(&mut self, sv: &Rc<StructV>, f: &str, keys: &[usize], span: Span) -> bool {
        let me = (Rc::as_ptr(sv) as usize, f.to_string());
        self.in_kind.push(me);
        let r = self.given_known_in_kind(sv, keys, span);
        self.in_kind.pop();
        r
    }

    fn given_known_in_kind(&mut self, sv: &Rc<StructV>, keys: &[usize], span: Span) -> bool {
        let names: Vec<String> = sv
            .pieces
            .iter()
            .filter_map(|p| match p {
                Piece::Lit { lit, .. } if !keys.contains(&lit.key) => Some(lit.written.iter().cloned().collect::<Vec<_>>()),
                _ => None,
            })
            .flatten()
            .collect();
        // (what it is given: a field of those literals worked out from the others, such as
        // a copy's `history` or `view`, is not given, and is not looked at)
        let names: Vec<String> = names.into_iter().filter(|n| self.field_is_given(sv, n)).collect();
        if names.is_empty() {
            return false;
        }
        let me = Rc::as_ptr(sv) as usize;
        for n in names {
            if self.in_kind.iter().any(|(p, g)| *p == me && *g == n) {
                return false;
            }
            let Ok(v) = self.field(sv, &n, span) else { return false };
            if !known_in_kind(&v) {
                return false;
            }
        }
        true
    }

    /// Whether a field of one of the definitions a struct value is made of is being worked
    /// out (`active`).
    pub(crate) fn combines_with_itself(&self, sv: &StructV) -> bool {
        sv.pieces.iter().any(|p| match p {
            Piece::Lit { lit, .. } => self.active.iter().any(|(k, _)| *k == lit.key),
            _ => false,
        })
    }

    /// Whether every field a struct value is given (`field_is_given`) is known in kind, as
    /// `given_known_in_kind` asks.
    pub(crate) fn given_known(&mut self, sv: &Rc<StructV>, span: Span) -> bool {
        let given: Vec<String> = sv.fields().into_iter().filter(|g| self.field_is_given(sv, g)).collect();
        for g in given {
            let Ok(v) = self.field(sv, &g, span) else { return false };
            if !known_in_kind(&v) {
                return false;
            }
        }
        true
    }

    /// The field `f` of a struct value: the meet of every statement about `f` in every piece,
    /// each seen from its own scope, where field names mean what the fields hold in this
    /// same value (section 3).
    pub fn field(&mut self, sv: &Rc<StructV>, f: &str, span: Span) -> R<V> {
        // what an export holds is read by Rust (`unused.rs`); what its fields are worked out
        // from is read only where the program reads it
        let r = if self.unused_all == 0 {
            self.field_of_struct(sv, f, span)
        } else {
            self.note_read_of(sv, f);
            let saved = std::mem::replace(&mut self.unused_all, 0);
            let r = self.field_of_struct(sv, f, span);
            self.unused_all = saved;
            r
        };
        // a field worked out apart from the arm it is read in (kept since) is, inside the
        // arm, what the arm's facts leave of it: a handler's `state`, a choice on whether a
        // step is there, read in an arm that knows one is
        match r {
            Ok(v @ (V::Choice(..) | V::Guarded(..))) if !self.arm_lengths.is_empty() => Ok(self.known_in_arm(v)),
            other => other,
        }
    }

    /// `v` with each choice the facts of the arms around decide made.
    pub(crate) fn known_in_arm(&mut self, v: V) -> V {
        use crate::facts::V3;
        match v {
            V::Choice(c, a, b) => match self.prove_in_arm(c) {
                V3::Yes => {
                    self.arm_reads += 1;
                    self.known_in_arm((*a).clone())
                }
                V3::No => {
                    self.arm_reads += 1;
                    self.known_in_arm((*b).clone())
                }
                V3::Unknown => V::Choice(c, a, b),
            },
            V::Guarded(c, x) => match self.prove_in_arm(c) {
                V3::Yes => {
                    self.arm_reads += 1;
                    self.known_in_arm((*x).clone())
                }
                V3::No => {
                    self.arm_reads += 1;
                    V::Never
                }
                V3::Unknown => V::Guarded(c, x),
            },
            other => other,
        }
    }

    /// The key a field's value is kept under in its struct's memo when working it out met a
    /// test that a field nobody narrows decides one way read as its set and another read as
    /// one value given later (`depends_on_reading`): a key for each way to read (the set, in
    /// the program; one member to choose, `choosing`, or an input, lowered for Rust, which
    /// read alike). A value that met no such test is kept under the field's name, the same
    /// for every way.
    pub fn memo_key(&self, f: &str) -> String {
        let mut k = String::with_capacity(f.len() + 1);
        k.push(self.memo_prefix() as char);
        k.push_str(f);
        k
    }

    /// The shared memo key (`memo_key_of`) spelt `prefix` (none: no char) then `f`, through
    /// `key_cache`.
    pub(crate) fn key_of(&mut self, prefix: Option<u8>, f: &str) -> Rc<str> {
        let p = prefix.map_or(0usize, |c| c as usize + 1);
        let i = ((f.as_ptr() as usize >> 3) ^ f.len().wrapping_mul(31) ^ p.wrapping_mul(0x9e37)) % KEY_CACHE;
        if let Some(k) = &self.key_cache[i] {
            let b = k.as_bytes();
            let same = match prefix {
                Some(c) => b.len() == f.len() + 1 && b[0] == c && &b[1..] == f.as_bytes(),
                None => b == f.as_bytes(),
            };
            if same {
                return k.clone();
            }
        }
        let k = match prefix {
            Some(c) => memo_key_of(KeyBuf::default().key(c, f)),
            None => memo_key_of(f),
        };
        self.key_cache[i] = Some(k.clone());
        k
    }

    /// The first char of `memo_key`.
    pub(crate) fn memo_prefix(&self) -> u8 {
        // (worked out while only the sets fields say are asked, `declare`, a `match` is `_`:
        // kept for that way to read alone)
        if self.declare > 0 {
            return 4;
        }
        // (lowered for Rust, every field nobody narrows is read as one value given later, as
        // inside `choosing`: the two read alike)
        if self.choosing > 0 || self.for_rust {
            1
        } else {
            3
        }
    }

    /// The way to read a value kept apart for Rust only is kept under (`MKey::prefix`): a value
    /// whose work met a test decided one way lowered for Rust and the same way in every other
    /// way to read (`rust_tests`).
    pub(crate) fn rust_prefix(&self) -> u8 {
        if self.for_rust {
            5
        } else {
            6
        }
    }


    /// Whether a test over the term `t` is decided one way for a set and another for a value
    /// given later (`reads_input` depends on where it is asked): it reads a symbol that is not
    /// a list of events. A field worked out with such a test is kept under the key of the way
    /// it was read (`memo_key`); one worked out with none is the same either way, and is kept
    /// under its name, for every way to read (`mode_tests`).
    pub fn depends_on_reading(&self, t: TermId) -> bool {
        let mut stack = vec![t];
        let mut seen = std::collections::HashSet::new();
        while let Some(x) = stack.pop() {
            if !seen.insert(x) || self.input_terms.contains(&x) {
                continue;
            }
            match &self.cx.terms[x as usize] {
                Term::Sym(_) | Term::Port(_) | Term::Param(..) => return true,
                other => stack.extend(other.children()),
            }
        }
        false
    }

    fn field_of_struct(&mut self, sv: &Rc<StructV>, f: &str, span: Span) -> R<V> {
        let w = match self.field_begin(sv, f, span)? {
            Ok(v) => return Ok(v),
            Err(w) => w,
        };
        let base = self.tail_sets.len();
        let r = self.field_work(&w, span);
        if self.tail_req.is_some() {
            return self.tail_chain(w, r, base, span);
        }
        self.field_end(w, r, span)
    }

    /// Whether a field's work may leave a read in its tail to its caller (`tail_chain`): in
    /// the plain way of working out known values only. (Inside a choice made as the program
    /// runs, while only sets are asked, lowered for Rust, for tooling, or for the event
    /// runtime, a field's value is more than its statement's, and the read is made as written.)
    pub(crate) fn tail_mode(&self) -> bool {
        self.residual == 0
            && self.over_set == 0
            && self.declare == 0
            && !self.for_rust
            && self.uses.is_none()
            && self.ins.is_none()
            && self.export_reads.is_none()
            && !self.vol_on()
    }

    /// Whether a copy or a meet takes the fields it does not change as they are
    /// (`settled_fields`): in the plain way of working out known values, and in a program kept
    /// for a run of events (OPEN_QUESTIONS 132: a value of an earlier round is that round's, and
    /// its fields worked out again in a later round would read that round's names). Not inside
    /// a choice made as the program runs, while only sets are asked, lowered for Rust or for
    /// tooling, nor in the program the event runtime compiles again for each event (what a
    /// kept program is checked against, `kept_agrees`).
    pub(crate) fn settles_copies(&self) -> bool {
        self.residual == 0
            && self.over_set == 0
            && self.declare == 0
            && !self.for_rust
            && self.uses.is_none()
            && self.export_reads.is_none()
            && (self.vol_on() || self.ins.is_none())
    }

    /// A chain of fields each of which is a read of the next in its tail (`lex` → `lex` → …,
    /// a struct whose field narrows the same definition again in tail position): worked out
    /// in a loop, one field after another at the same depth, instead of each one a level
    /// deeper on the Rust stack. Then each is finished, innermost first, as the reads would
    /// have finished them: the struct read is needed (`need_struct`, what its other fields
    /// say), the sets of the `S: e`s the read was in the tail of are met with its value
    /// (`TailSet`), and each field keeps the value in its memo. `base`: how many `TailSet`s
    /// there were before the first field's work (those after it are the chain's).
    fn tail_chain(&mut self, first: FieldWork, r: R<V>, base: usize, span: Span) -> R<V> {
        // (most chains are a step or two: kept on the stack)
        let mut works: smallvec::SmallVec<[FieldWork; 2]> = smallvec::smallvec![first];
        let mut reads: smallvec::SmallVec<[(TailRead, Vec<TailSet>); 2]> = smallvec::SmallVec::new();
        // the checks a read one level deeper would begin of the structs read (`chain_check`),
        // each inside those begun around it: its keys, the struct, and which read it is (at most
        // `MAX_NEST` of them)
        let mut begun: Vec<(CheckKeys, Rc<StructV>, usize)> = Vec::new();
        let mut r = r;
        // the value of the last read, when it was there without work (kept, or given)
        let mut last: Option<R<V>> = None;
        while let Some(t) = self.tail_req.take() {
            // (the sets met on the way to the read, by the work that left it)
            let sets = self.tail_sets.split_off(base);
            if r.is_err() {
                break;
            }
            // the struct is needed: its twin, as `need_struct` takes it
            let sv = match self.twin(t.sv.clone(), span) {
                Ok(s) => s,
                Err(e) => {
                    r = Err(e);
                    break;
                }
            };
            let t = TailRead { sv, ..t };
            // a read one level deeper needs the struct first, and so begins its check inside
            // the checks begun around it (`struct_state`), where a struct of a definition being
            // checked is taken as having a value
            let check = self.chain_check(&t.sv, &begun);
            // that check works out the fields the struct is given where it is made (`{ n: ^n -
            // 1 }`): worked out so here too, before the read goes on; when one is empty or
            // fails, or the check is decided already as one that may be empty, the struct is
            // read as a read one level deeper reads it, and is empty or fails there as it
            // would (`n: n + 1`, which needs itself, no longer goes on without end until the
            // budget is spent)
            let (keys, decided) = match check {
                super::strict::ChainCheck::Begins(k) => (Some(k), false),
                super::strict::ChainCheck::MayBeEmpty => (None, true),
                super::strict::ChainCheck::Not => (None, false),
            };
            if keys.is_some() || decided {
                let n = self.push_chain_checks(&begun, usize::MAX);
                let fails = match &keys {
                    Some(k) => self.given_fields_fail(&t.sv, k, &t.f, span),
                    None => true,
                };
                let v = fails.then(|| self.read_struct_field(t.sv.clone(), &t.f, span));
                self.pop_chain_checks(n);
                if let Some(k) = keys {
                    begun.push((k, t.sv.clone(), reads.len()));
                }
                if let Some(v) = v {
                    reads.push((t, sets));
                    last = Some(v);
                    break;
                }
            }
            match self.field_begin(&t.sv, &t.f, span) {
                Err(e) => {
                    reads.push((t, sets));
                    last = Some(Err(e));
                    break;
                }
                Ok(Ok(v)) => {
                    reads.push((t, sets));
                    last = Some(Ok(v));
                    break;
                }
                Ok(Err(w)) => {
                    reads.push((t, sets));
                    r = self.field_work(&w, span);
                    works.push(w);
                }
            }
        }
        self.tail_req = None;
        self.tail_sets.truncate(base);
        let mut val = match last {
            Some(x) => x,
            None => {
                let w = works.pop().expect("a field's work");
                self.field_end(w, r, span)
            }
        };
        // each struct read is needed once its field is worked out, innermost first; a read
        // one level deeper needs it before, inside the check of the struct read around it
        // (`struct_state`, which works that struct's fields out), and a struct of a definition
        // being checked there is taken as having a value. So each struct read is finished
        // with the checks the reads around it would have begun in progress (`checking`).
        // (the checks of the reads before the last, pushed; each let go of once the read after
        // it is finished)
        let mut pushed = self.push_chain_checks(&begun, reads.len().saturating_sub(1));
        while let Some((t, sets)) = reads.pop() {
            val = self.finish_tail_read(t, val, span);
            if pushed > 0 && begun[pushed - 1].2 + 1 == reads.len() {
                self.pop_chain_checks(1);
                pushed -= 1;
            }
            for s in sets {
                val = val.and_then(|v| self.refine_named(s.a, v, s.span, |_| (s.left_q, s.right_q, false)));
            }
            let w = works.pop().expect("the work that read it");
            val = self.field_end(w, val, span);
        }
        val
    }

    /// Pushes the checks the reads of the chain before read `upto` have begun (`checking`):
    /// how many.
    fn push_chain_checks(&mut self, begun: &[(CheckKeys, Rc<StructV>, usize)], upto: usize) -> usize {
        let mut n = 0;
        for (k, sv, i) in begun {
            if *i >= upto {
                break;
            }
            self.checking.push(k.clone());
            self.checking_structs.push(sv.clone());
            n += 1;
        }
        n
    }

    fn pop_chain_checks(&mut self, n: usize) {
        for _ in 0..n {
            self.checking.pop();
            self.checking_structs.pop();
        }
    }

    /// A read left by a field's tail, finished once the field read is worked out: the struct
    /// is needed (`read_struct_field`), and the value is named as `get_field` and a read in
    /// the program name it.
    fn finish_tail_read(&mut self, t: TailRead, v: R<V>, span: Span) -> R<V> {
        let v = v?;
        let r = match self.need_struct(t.sv.clone(), span)? {
            V::Struct(_) => v,
            V::Guarded(c, _) => guard(c, v),
            _ => V::Never,
        };
        if let (V::Res(term, _), true) = (&r, written_by_program(&t.sv, &t.f)) {
            self.cx.name_term(*term, &t.f, false);
        }
        if !t.lib {
            self.name_terms_of(&r, &t.f, true);
        }
        Ok(r)
    }

    /// The start of working out the field `f` of `sv`: its value when it is known or decided
    /// at once (kept, given, being worked out), or else the field marked as being worked out
    /// and what `field_end` needs to finish it.
    fn field_begin(&mut self, sv: &Rc<StructV>, f: &str, span: Span) -> R<Result<V, FieldWork>> {
        let fs = Sym::of(f);
        // (a field kept already, what most reads find: looked up first, by its keys as they
        // are kept, without making them; only a field the struct has is kept)
        // (and where nothing is kept, whether it is being worked out, and under which key:
        // looked at again below only when something may have been worked out since)
        let mut first_busy: Option<usize> = None;
        let kept = {
            let memo = sv.memo.borrow();
            match memo.get_first_spelt(self.memo_prefix(), self.rust_prefix(), fs) {
                Some((Slot::Done(v), i)) => Some((Ok(v.clone()), i)),
                Some((Slot::Failed(e), i)) => Some((Err((**e).clone()), i)),
                Some((Slot::Busy, i)) => {
                    first_busy = Some(i);
                    None
                }
                None => None,
            }
        };
        if let Some((r, i)) = kept {
            // (a value kept for this way to read only says so to what reads it, `mode_tests`)
            match i {
                0 => self.mode_tests += 1,
                1 => self.rust_tests += 1,
                _ => {}
            }
            if self.vol.round != 0 && sv.read_log_has(f) && !sv.rare(|r| r.key_given.iter().any(|g| g == f)) {
                self.vol_read();
            }
            return r.map(Ok);
        }
        // (a member a statement whose path begins with a pattern gives every value the pattern
        // fits, `self`, is a field of the struct, worked out and kept as its others are:
        // `field_statements`, `owners.rs`)
        let has = sv.has_sym(fs);
        if !has && !self.owner_gives(sv, f, span)? {
            // a name no one gave, under a rule: what the rule says such a field is, not
            // known yet (section 7, "Rules"). A rule that says such a field is `never` says
            // there is none: the name is not a field, as without the rule. (Kept per name: a
            // rule that reads its own members, `fib[n - 1]`, works each out once.)
            if let Some(t) = self.rules_for(sv, f, span)? {
                if !t.is_never() {
                    return Ok(Ok(t));
                }
            }
            return err(
                "E-NO-FIELD",
                span,
                format!("nothing says this struct has a field `{f}`"),
            );
        }
        // a struct made only of given fields (a value carried as data: an event, what a
        // watched part was) has each of them as given: nothing to work out or to keep
        if sv.refines.borrow().is_empty() && sv.pieces.iter().all(|p| matches!(p, Piece::Given { .. })) {
            if let Some(v) = sv.pieces.iter().find_map(|p| match p {
                Piece::Given { name, val } if name == f => Some(val.clone()),
                _ => None,
            }) {
                return Ok(Ok(v));
            }
        }
        // (a field the struct was given, which its key holds the value of, is what the struct
        // is: reading it reads no log, whatever working it out read, `vol.rs`)
        if self.vol.round != 0 && sv.read_log_has(f) && !sv.rare(|r| r.key_given.iter().any(|g| g == f)) {
            self.vol_read();
        }
        // (the slot looked at is let go before anything is worked out: a field being worked
        // out, read again, works its statements out, which may fill other fields of `sv`)
        // (looked up without making the keys: most reads find the field kept)
        let busy = if has && self.declare == 0 {
            // (nothing was worked out since the look above: what it found, a field being
            // worked out or none, is so still; a field kept for this way to read only says so
            // to what reads it once it is kept, `mode_tests`)
            first_busy.is_some()
        } else {
            let memo = sv.memo.borrow();
            let (slot, own, rust) = match memo.get_first_spelt(self.memo_prefix(), self.rust_prefix(), fs) {
                Some((x, 0)) => (Some(x), true, false),
                Some((x, 1)) => (Some(x), false, true),
                Some((x, _)) => (Some(x), false, false),
                None => (None, false, false),
            };
            // (a value kept for this way to read only says so to what reads it, `mode_tests`)
            if own && !matches!(slot, Some(Slot::Busy)) {
                self.mode_tests += 1;
            }
            if rust && !matches!(slot, Some(Slot::Busy)) {
                self.rust_tests += 1;
            }
            match slot {
                Some(Slot::Done(v)) => return Ok(Ok(v.clone())),
                Some(Slot::Failed(e)) => return Err((**e).clone()),
                Some(Slot::Busy) => true,
                // (asked while only sets are asked, `declare`: a field being worked out the
                // way it is read there otherwise is being worked out)
                None if self.declare > 0 => {
                    let m = if self.choosing > 0 || self.for_rust { 1 } else { 3 };
                    matches!(memo.get_key(MKey::new(m, fs)), Some(Slot::Busy))
                }
                None => false,
            }
        };
        let mk = MKey::new(self.memo_prefix(), fs);
        let fr = fs;
        let tests_before = self.mode_tests;
        let rust_before = self.rust_tests;
        // "In `{ n: n - 1 }` the two `n`s are the same field, and nothing is one less than
        // itself": a field whose value needs itself has none. When its other statements (those
        // not being worked out) give it a known value, that is its value.
        if busy {
            self.field_cycles += 1;
            self.busy_hits.push((Rc::as_ptr(sv), f.to_string()));
            // a `for` that reads it waits until it is read, as for a name being worked out
            // (section 8: a list that reads itself by position, here a field's)
            self.busy_seen += 1;
            let v = self.field_statements(sv, f, span, true)?;
            // (inside an `outer_field` of another struct, begun after this field was: that
            // field cannot be decided there, so nothing more is worked out for it, `strict.rs`)
            if !matches!(v, V::Val(_)) {
                if let Some(&(me, base)) = self.outer_stack.last() {
                    let p = Rc::as_ptr(sv);
                    if p != me && self.fields_working[..base.min(self.fields_working.len())].iter().any(|(q, g)| *q == p && **g == *f) {
                        return err(super::strict::OUTER_BUSY, span, format!("`{f}` is being worked out around this"));
                    }
                }
            }
            return Ok(Ok(match v {
                V::Val(_) => v,
                _ => {
                    if self.self_reads.len() < 8 {
                        self.note_self_read(f);
                    }
                    // inside a choice made as the program runs, the arm this is in is empty:
                    // kept, so that Rust is not made of what is left (rust-gaps G0)
                    if self.residual > 0 {
                        self.needs_itself.push((f.to_string(), span, None));
                    }
                    V::Never
                }
            }));
        }
        // A struct that combines with itself (section 8): when the same field of the same
        // definition is asked for again inside a choice made as the program runs, what is
        // known is the set its statements say it is in.
        let mut keys: smallvec::SmallVec<[usize; 4]> = smallvec::SmallVec::new();
        for p in &sv.pieces {
            if let Piece::Lit { lit, skip, .. } = p {
                if lit.shape.slot(fs).is_some() && (skip.is_empty() || !skip.contains(f)) {
                    keys.push(lit.key);
                }
            }
        }
        // (a body worked out for members known only as the program runs, `build_template`, is
        // a choice made then too, for a copy of the value the field is of: a handler's `sent`,
        // read from a copy one step ago in `states[0..1]`, is built from itself, not worked out
        // again one copy deeper without end. Only for a copy: an element's `html` met again in
        // a body, read through no copy, is worked out as written)
        let copy_in_body = !self.cx.building.is_empty()
            && sv.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, copied: true, .. } if keys.contains(&lit.key)));
        let again = (self.residual > 0 || self.over_set > 0 || copy_in_body)
            && keys
                .iter()
                .any(|k| self.active.iter().any(|(k2, f2)| k2 == k && *f2 == fs))
            && !self.kind_of_given(sv, f, &keys, span);
        // the same field asked again while the set it is in is being built (below): what has
        // been built so far
        // (made only for a field asked again: most fields are not)
        let fix_key = if again {
            let mut k = keys.to_vec();
            k.sort();
            (k, f.to_string())
        } else {
            (Vec::new(), String::new())
        };
        if again {
            if let Some(so_far) = self.fixing.get(&fix_key).cloned() {
                return self.built_so_far(so_far).map(Ok);
            }
        }
        // A field asked again on values not known, of a copy of the value it is a field of
        // (`{ ..s, steps: rest }`, which is `s` given a part of what it was given: a copy keeps
        // the place of what it copies): the field mentions itself, so it holds what can be
        // built in finitely many steps (section 8, "A name that mentions itself"), starting
        // from none of it and building again from what was built. A struct that combines with
        // itself by making a new value of its definition (`fact: { n: m - 1 }`) says the set
        // each computed field is in instead (`again`, `self_call`).
        let mentions_itself = again
            && sv.pieces.iter().any(|p| matches!(p, Piece::Lit { lit, copied: true, .. } if keys.contains(&lit.key)));
        self.arm_reads += again as u64;
        let hits = self.busy_hits.len();
        sv.memo.borrow_mut().insert(mk, Slot::Busy);
        self.fields_working.push((Rc::as_ptr(sv), fr));
        self.lenient += 1;
        for k in &keys {
            self.active.push((*k, fr));
        }
        self.vol_push();
        Ok(Err(FieldWork {
            sv: sv.clone(),
            f: fr,
            mk,
            keys,
            tests_before,
            rust_before,
            hits,
            again,
            mentions_itself,
            fix_key,
        }))
    }

    /// The work of a field begun with `field_begin`: its statements worked out. In the plain
    /// way to read (`tail_mode`), a field whose one statement ends in reading a field of a
    /// struct made there (`(lex: { … }).value` in an arm) leaves that read to its caller as
    /// `tail_req` (`field_of_struct`).
    fn field_work(&mut self, w: &FieldWork, span: Span) -> R<V> {
        let (sv, f, again, mentions_itself) = (&w.sv, &*w.f, w.again, w.mentions_itself);
        let fix_key = &w.fix_key;
        let built = if mentions_itself { self.build_from_itself(sv, f, fix_key, span) } else { Ok(None) };
        let r = match built {
            Ok(Some(b)) => Ok(b),
            Err(e) => Err(e),
            Ok(None) => {
                if again {
                    self.declare += 1;
                }
                self.may_tail = !again && self.tail_mode();
                let r = self.field_statements(sv, f, span, false);
                self.may_tail = false;
                if again {
                    self.declare -= 1;
                }
                r
            }
        };
        r
    }

    /// The end of working out a field: `r`, what its work gave, kept in the struct's memo.
    fn field_end(&mut self, w: FieldWork, r: R<V>, span: Span) -> R<V> {
        let FieldWork { sv, f: fr, mk, keys, tests_before, rust_before, hits, again, .. } = w;
        let (sv, f) = (&sv, fr.as_str());
        let (read_log, read_root) = self.vol_pop2();
        let me = Rc::as_ptr(sv);
        // (most often the last one, pushed by `field_begin` with this very name)
        match self.fields_working.last() {
            Some((p, g)) if *p == me && *g == fr => {
                self.fields_working.pop();
            }
            _ => {
                if let Some(i) = self.fields_working.iter().rposition(|(p, g)| *p == me && *g == fr) {
                    self.fields_working.truncate(i);
                }
            }
        }
        // the hits on this field while it was being worked out are over: it has its answer
        // now, which is what the fields around it read (only those worked out inside it read
        // it while it had none)
        if self.busy_hits.len() > hits {
            let mut i = hits;
            while i < self.busy_hits.len() {
                if self.busy_hits[i].0 == me && self.busy_hits[i].1 == f {
                    self.busy_hits.remove(i);
                } else {
                    i += 1;
                }
            }
        }
        if read_log {
            sv.rare_mut().read_log.get_or_insert_with(Default::default).insert(f.to_string());
        }
        if read_root {
            let mut rare = sv.rare_mut();
            let rf = rare.root_fields.get_or_insert_with(Default::default);
            if !rf.iter().any(|x| x == f) {
                rf.push(f.to_string());
            }
        }
        for _ in &keys {
            self.active.pop();
        }
        self.lenient -= 1;
        // what the statements give, as a value of the field: a field asked again on values not
        // known is what the struct combining with itself gives (`self_call`), and a struct is a
        // member of its holder. (Done before the field's slot is let go: when this fails, that
        // is the field's answer as the statements' error would be; a field left being worked
        // out would be read as one that needs itself wherever it is read next.)
        let r = r.and_then(|v| {
            // (a list whose first members are known, asked again (`history` of a copy of the
            // value it is a field of: `[s, ..rest]`): those members are known, the rest is what
            // its statements say)
            let keep_known = again && matches!(&v, V::List(l) if !l.items.is_empty() && l.tail.is_some());
            Ok(if keep_known {
                v
            } else if again {
                match self.self_call(sv, f, &keys, &v, span)? {
                    Some(x) => x,
                    None => {
                        let d = self.to_desc(&v);
                        let t = self.fresh_sym(d);
                        self.view(t, v)?
                    }
                }
            } else {
                self.field_value_of(sv, f, v)?
            })
        });
        let v = match r {
            Ok(v) => v,
            Err(e) => {
                // the error is the field's answer, kept as a value is (otherwise each place
                // that asks, and catches it, works the field out again, and a chain of
                // such fields is worked out a number of times that grows with its length);
                // going too deep is not kept: it depends on how deep the question was asked;
                // a value the runtime has not found yet is kept only while it looks
                // (`inputs.rs`, `as_it_was`)
                self.field_failed(sv, mk, &e, tests_before, rust_before);
                return Err(e);
            }
        };
        self.field_named(sv, f, &v, span);
        let key = if self.mode_tests != tests_before || self.declare > 0 {
            mk
        } else if self.rust_tests != rust_before {
            MKey::new(self.rust_prefix(), fr)
        } else {
            MKey::plain(fr)
        };
        // a value worked out while it read a field of another struct that was being worked
        // out (which it then found empty) is not kept: it is worked out again once that field
        // has its value (`strict.rs`, `outer_field`)
        let provisional = self.busy_hits.get(hits..).is_some_and(|h| h.iter().any(|(p, _)| *p != me));
        {
            let mut memo = sv.memo.borrow_mut();
            memo.remove_key(mk);
            if !provisional && self.keeps() {
                memo.insert(key, Slot::Done(v.clone()));
            }
        }
        if self.outer_depth == 0 && hits == 0 {
            self.busy_hits.clear();
        }
        if self.arm_scopes > 0 {
            self.arm_memo.push((Rc::downgrade(sv), key));
        }
        Ok(v)
    }

    /// What a field's statements gave, as the field's value (`field_end`): one value as it is,
    /// a set the library's provided part works out from as it is, anything else a member of
    /// the struct's term.
    pub(crate) fn field_value_of(&mut self, sv: &Rc<StructV>, f: &str, v: V) -> R<V> {
        Ok(if v.is_value() && !matches!(&v, V::Struct(x) if super::rules::rule_only(x).is_some()) {
            v
        } else if super::residual::sets_without_term(&v)
            && sv.pieces.iter().any(|p| matches!(p, Piece::Provided { .. }))
            && !self.for_rust
            && self.export_reads.is_none()
            && self.ins.is_none()
            && !self.vol_on()
        {
            // a struct the library works out a field of (`format`, given the pieces of a
            // text with holes): what it is given as sets that hold no term (`with: [p,
            // Str]` of `f"{p}{Str}"`), and what it gives from them, are those sets as
            // they are: nothing in them is given later, so no member of them stands for
            // it (DESIGN_TYPES §7; lowered for Rust or for a host, a member is made)
            v
        } else {
            let base = self.inst(sv);
            self.make_member(v, Origin::Field(base, Value::kw(f)))?
        })
    }

    /// A field's error, kept as its value (`field_end`).
    pub(crate) fn field_failed(&mut self, sv: &Rc<StructV>, mk: MKey, e: &Error, tests_before: u64, rust_before: u64) {
        let fr = mk.field;
        sv.memo.borrow_mut().remove_key(mk);
        if e.code != "E-DEPTH" && e.code != super::strict::OUTER_BUSY && self.keeps() {
            let key = if self.mode_tests != tests_before || self.declare > 0 {
                mk
            } else if self.rust_tests != rust_before {
                MKey::new(self.rust_prefix(), fr)
            } else {
                MKey::plain(fr)
            };
            if e.code == super::inputs::PENDING {
                if let Some(ins) = self.ins.as_mut() {
                    ins.waiting.push((Rc::downgrade(sv), key.text().to_string()));
                }
            }
            sv.memo
                .borrow_mut()
                .insert(key, Slot::Failed(Box::new(e.clone())));
        }
    }

    /// What a field's value is named and placed by (`field_end`).
    pub(crate) fn field_named(&mut self, sv: &Rc<StructV>, f: &str, v: &V, span: Span) {
        let me = Rc::as_ptr(sv);
        let v = v.clone();
        // the field a value is given as names it too (`db` of `UserProfile: { db: … }`),
        // where no field it is read through named it first
        // (asked only of a value with a term to name)
        if matches!(v, V::Res(..) | V::Map(_) | V::Choice(..) | V::Guarded(..)) && written_by_program(sv, f) {
            self.name_terms_of(&v, f, false);
        }
        // a choice of scalars (`class: match user { Missing => "user missing", _ => "user" }`)
        // is named when it is written as a term
        fn scalars(v: &V) -> bool {
            match v {
                V::Val(_) | V::Res(..) => true,
                V::Choice(_, a, b) => scalars(a) && scalars(b),
                _ => false,
            }
        }
        if let (V::Choice(c, a, b), true, true) = (&v, scalars(&v), matches!(v, V::Choice(..)) && written_by_program(sv, f)) {
            let side = |x: &V| match x {
                V::Val(k) => Some(crate::cx::side_key_val(k)),
                V::Res(t, _) => Some(crate::cx::side_key_term(*t)),
                _ => None,
            };
            if let (Some(ka), Some(kb)) = (side(a), side(b)) {
                self.cx.choice_conds.insert(*c);
                self.cx
                    .choice_names
                    .entry((*c, ka, kb))
                    .or_insert_with(|| f.to_string());
            }
        }
        // a struct read as a field of a placed struct is at that field (book, "Identity"); a
        // struct whose own id names its place (`place_by_id`) is placed by working it out
        if f != "id"
            && matches!(&v, V::Struct(x) if x.place.borrow().is_none())
            && sv.place.borrow().is_none()
            && sv.has("id")
            && !self.fields_working.iter().any(|(p, g)| *p == me && *g == "id")
        {
            let _ = self.field(sv, "id", span);
        }
        let parent = sv.place.borrow().clone();
        if let Some(p) = parent {
            self.place_at(&v, || format!("{} → {f}", p.name));
        }
    }

    /// What a field of a struct that combines with itself builds (section 8, "A name that
    /// mentions itself"): its statements worked out with the field, asked again, holding
    /// nothing, then what that built, and so on until nothing new is built. A bound of a
    /// range that keeps moving is let go (the range grows without end). Built so only when
    /// what is built is plain values (numbers, texts, tags: what a step carries from one
    /// value to the next); otherwise, or when nothing settles, `None`: the field is any
    /// value, as its statements say. Not built (`E-UNSUPPORTED`) when the statements cannot
    /// be worked out on these values (they read what a value not known may not have): that
    /// is told where the field is read.
    fn build_from_itself(&mut self, sv: &Rc<StructV>, f: &str, key: &(Vec<usize>, String), span: Span) -> R<Option<V>> {
        const ROUNDS: usize = 12;
        const LET_GO_AFTER: usize = 3;
        let mut so_far = V::Never;
        for round in 0..ROUNDS {
            // (what is worked out meanwhile may hold what was built so far: forgotten after)
            // (worked out in full: not only as the set a field asked again says it is in)
            self.fixing.insert(key.clone(), so_far.clone());
            let declaring = std::mem::take(&mut self.declare);
            let r = self.forgetting_after(|ev| ev.field_statements(sv, f, span, false));
            self.declare = declaring;
            self.fixing.remove(key);
            let v = match r {
                Ok(v) => v,
                Err(e) => {
                    return unsupported(
                        span,
                        &format!("the set `{f}` is in, built from itself on sets of many values (building it met: {})", e.message),
                    )
                }
            };
            let got = self.top_ref(v);
            if !plain_desc(&self.to_desc(&got)) {
                return Ok(None);
            }
            if self.includes(&got, &so_far)? {
                return Ok(Some(so_far));
            }
            let next = V::union(vec![so_far.clone(), got]);
            so_far = if round >= LET_GO_AFTER { self.let_go_of_moving_bounds(&so_far, next) } else { next };
        }
        Ok(None)
    }

    /// `next` with each bound of its range that moved since `before` let go of.
    fn let_go_of_moving_bounds(&mut self, before: &V, next: V) -> V {
        let (a, b) = (self.to_desc(before), self.to_desc(&next));
        match (&*a, &*b) {
            (Desc::Range { lo: l0, hi: h0, .. }, Desc::Range { lo: l1, hi: h1, whole }) => {
                let lo = if l0 == l1 { l1.clone() } else { None };
                let hi = if h0 == h1 { h1.clone() } else { None };
                V::Ty(range(lo, hi, *whole))
            }
            (_, Desc::Range { whole, .. }) => V::Ty(range(None, None, *whole)),
            _ => next,
        }
    }

    /// The field asked again while the set it is in is being built: one value of what has
    /// been built so far (none, the first time: that way the field is not reached).
    pub(crate) fn built_so_far(&mut self, so_far: V) -> R<V> {
        if so_far.is_never() {
            return Ok(V::Never);
        }
        let d = self.to_desc(&so_far);
        let t = self.fresh_sym(d);
        self.view(t, so_far)
    }

    /// The meet of the statements about `f`. With `others`, only those not being worked out
    /// now.
    /// The scope of the braces `group` of `sv`, seen from `env`: the same scope for each field
    /// of the struct, not a new one each time. The last `BRACES_SCOPES` are kept, each in a
    /// place found from the struct, the braces and `env` (`braces_scopes`): a struct whose
    /// field's work went deep through many others finds its scope there still.
    /// A field given as written (`Piece::Later`), worked out as where it was made: the rules
    /// opened since (`rule_sets_open`) are not around it.
    pub(crate) fn later_value(&mut self, expr: &AstRef<ast::Expr>, env: &Env, open: usize) -> R<V> {
        let keep = open.min(self.rule_sets_open.len());
        let since = self.rule_sets_open.split_off(keep);
        let v = self.eval(expr.get(), env);
        self.rule_sets_open.extend(since);
        v
    }

    pub(crate) fn braces_scope(&mut self, sv: &Rc<StructV>, env: &Env, group: &Rc<Group>) -> Env {
        let k = ((Rc::as_ptr(sv) as usize >> 4) ^ (Rc::as_ptr(group) as usize >> 3) ^ (Rc::as_ptr(env) as usize >> 5)).wrapping_mul(0x9e37_79b9) >> 7;
        let k = k % BRACES_SCOPES;
        if self.braces_scopes.is_empty() {
            self.braces_scopes.resize(BRACES_SCOPES, None);
        }
        if let Some(e) = &self.braces_scopes[k] {
            if let (Frame::Struct { group: g, this }, Some(p)) = (&e.frame, &e.parent) {
                if Rc::ptr_eq(this, sv) && Rc::ptr_eq(g, group) && Rc::ptr_eq(p, env) {
                    return e.clone();
                }
            }
        }
        let e = push_struct(env, group, sv);
        self.braces_scopes[k] = Some(e.clone());
        e
    }

    pub(crate) fn field_statements(&mut self, sv: &Rc<StructV>, f: &str, span: Span, others: bool) -> R<V> {
        let fs = Sym::of(f);
        // (whether the field's work may leave a read in its tail to its caller: asked once,
        // here, before anything else is worked out)
        let may_tail = std::mem::take(&mut self.may_tail);
        if field_profile_on() {
            let lit = sv.pieces.iter().rev().find_map(|p| match p {
                Piece::Lit { lit, skip, .. } if lit.written.contains(f) && !skip.contains(f) => Some(lit.line),
                _ => None,
            });
            let copy = if sv.pieces.iter().any(|p| matches!(p, Piece::Lit { copied: true, .. })) { "copy " } else { "" };
            FIELD_PROFILE.with(|m| *m.borrow_mut().entry(format!("{copy}{}:{f}", lit.unwrap_or(0))).or_insert(0) += 1);
        }
        // what a thing that handles events takes at this step, its `event` (`inputs.rs`): worked
        // out from its steps, as the runtime gives it
        if !others {
            if let Some(v) = self.event_field(sv, f)? {
                return Ok(v);
            }
        }
        // a field the library's provided part answers (section 10): its answer, when there
        // is one, is the field's value; otherwise the written statements are
        // (the pieces are looked at where they are: a struct's pieces never change)
        for i in 0..sv.pieces.len() {
            if let Piece::Provided { name, op } = &sv.pieces[i] {
                if name == f {
                    if let Some(v) = self.provided_answer(*op, sv, span)? {
                        return Ok(v);
                    }
                }
            }
        }
        // a field said by one statement and nothing else: its value is that statement's, so a
        // read in the statement's tail is the field's value (`tail_chain`)
        let tail = may_tail && !others && one_statement_only(sv, f);
        let mut acc = V::Any;
        let me = Rc::as_ptr(sv) as usize;
        // what each piece says of the field, for the `:`s the value was made by
        // (a `:` is checked where two pieces say something of the field: kept only then)
        let has_refines = !sv.refines.borrow().is_empty()
            && sv
                .pieces
                .iter()
                .filter(|p| match p {
                    Piece::Lit { lit, skip, .. } => lit.shape.slot(fs).is_some() && (skip.is_empty() || !skip.contains(f)),
                    Piece::Given { name, .. } => name == f,
                    _ => false,
                })
                .nth(1)
                .is_some();
        // (a vector used again, `said_bufs`: most fields of a narrowed definition have two)
        let mut said: Vec<Option<V>> = if has_refines {
            let mut b = self.said_bufs.pop().unwrap_or_default();
            b.resize(sv.pieces.len(), None);
            b
        } else {
            Vec::new()
        };
        let mut skipped = false;
        for i in 0..sv.pieces.len() {
            let mut piece_said: Option<V> = None;
            match &sv.pieces[i] {
                Piece::Lit {
                    lit,
                    skip,
                    env,
                    group,
                    copied,
                } => {
                    // (a set written in a statement is kept by where it is, `kept_set`, where
                    // the braces' names are the literal's own: no copy brings others in)
                    let keeps_sets = !*copied && lit.copies.is_empty();
                    // (the statements about the field, from the literal's shape)
                    let about = lit.shape.about(fs);
                    if about.is_empty() || (!skip.is_empty() && skip.contains(f)) {
                        continue;
                    }
                    let env2 = self.braces_scope(sv, env, group);
                    // (the scope of braces the statement writes, `X: { … }`: made only for
                    // a statement that writes braces, the same for this piece's statements)
                    let mut fg: Option<Rc<Group>> = None;
                    for &si in about {
                        let st = &lit.stmts[si as usize];
                        let key = (me, Rc::as_ptr(st) as usize);
                        if others && self.working.contains(&key) {
                            skipped = true;
                            continue;
                        }
                        self.working.push(key);
                        let n0 = self.cx.terms.len();
                        let v = match &st.left {
                            ast::Left::Pattern(ast::Pattern {
                                kind: ast::PatternKind::Name(_),
                                ..
                            }) => {
                                let writes_braces = matches!(
                                    st.right.kind,
                                    ast::ExprKind::Binary { op: ast::BinOp::Both, .. }
                                        | ast::ExprKind::Struct { .. }
                                        | ast::ExprKind::StructFor(_)
                                );
                                let g = if writes_braces {
                                    fg.get_or_insert_with(|| Rc::new(Group::default())).clone()
                                } else {
                                    self.no_group.clone()
                                };
                                self.tail_here = tail;
                                let v = self.eval_def_in(&st.right, &env2, &g, keeps_sets.then_some(st));
                                self.tail_here = false;
                                v
                            }
                            _ => self.pattern_piece(st, f, &env2, false),
                        };
                        // the steps made here remember this statement (section 13; `left.rs`)
                        self.note_origin(n0, self.cx.terms.len(), st, env);
                        self.working.pop();
                        let v = v?;
                        if !said.is_empty() {
                            piece_said = Some(match piece_said {
                                Some(x) => self.meet(x, v.clone(), st.span)?,
                                None => v.clone(),
                            });
                        }
                        acc = self.meet(acc, v, st.span)?;
                    }
                }
                Piece::Given { name, val } => {
                    if name == f {
                        if !said.is_empty() {
                            piece_said = Some(val.clone());
                        }
                        acc = self.meet(acc, val.clone(), span)?;
                    }
                }
                // (a field given as written: worked out now, where it is read)
                Piece::Later { name, expr, env, open } => {
                    if name == f {
                        let v = self.later_value(expr, env, *open)?;
                        if !said.is_empty() {
                            piece_said = Some(v.clone());
                        }
                        acc = self.meet(acc, v, span)?;
                    }
                }
                Piece::Provided { .. } | Piece::Rule(_) => {}
            }
            if !said.is_empty() {
                said[i] = piece_said;
            }
        }
        // (a `:` is checked where two pieces say something of the field: one says it alone)
        if has_refines && !skipped && said.iter().filter(|x| x.is_some()).count() >= 2 {
            // (held, not copied: a struct's `:`s are written when it is made, never after)
            let refines = sv.refines.borrow();
            for r in refines.iter() {
                self.check_refine(sv, f, r, &said, &acc)?;
            }
        }
        if said.capacity() > 0 && self.said_bufs.len() < 64 {
            said.clear();
            self.said_bufs.push(said);
        }
        // a condition of any piece that reads a path from this field narrows it (book,
        // "Conditions"); one that cannot is still checked as the struct's condition
        for i in 0..sv.pieces.len() {
            let Piece::Lit { lit, env, group, .. } = &sv.pieces[i] else { continue };
            for c in &lit.conds {
                let Some((root, fields)) = c.condition_path() else { continue };
                if root.name != f {
                    continue;
                }
                let env2 = push_struct(&env, &group, &sv);
                let x = self.eval(&c.right, &env2)?;
                if let Some(n) = self.narrow_by_path(acc.clone(), c, &fields, x)? {
                    acc = n;
                }
            }
        }
        // what a statement whose path begins with a pattern gives the struct of this name
        // (`owners.rs`): met with what the struct says
        if self.owners.names.contains(f) {
            if let Some(o) = self.owner_member(sv, f, span)? {
                acc = self.meet(acc, o, span)?;
            }
        }
        // the rules last: what was said of the field is then what a rule refuses
        for p in sv.pieces.iter() {
            if let Piece::Rule(r) = p {
                if let Some(t) = self.rule_value(r, f, Some(sv), span)? {
                    let before = acc.clone();
                    let none = t.is_never();
                    acc = self.meet(acc, t, span)?;
                    if acc.is_never() && !before.is_never() {
                        self.note_rule_refusal(sv, f, &before, r, none);
                    }
                }
            }
        }
        // an input the runtime has given already: what it gives (`inputs.rs`)
        if !others && self.ins.is_some() {
            if let Some(v) = self.given_input(sv, f)? {
                return Ok(v);
            }
        }
        // what a thing that handles events hears, as the members of what it received
        if !others {
            acc = self.events_field(sv, f, acc)?;
        }
        // an input of a thing: what the runtime gives it (`inputs.rs`)
        if !others && self.ins.is_some() {
            if let Some(v) = self.input_field(sv, f, &acc)? {
                return Ok(v);
            }
        }
        Ok(acc)
    }

    /// `A: B` only narrows (section 3, "Combining"): what the pieces `B` brings say of the
    /// field `f` must leave something of what `A`'s pieces say of it, and must not hold
    /// every member of it and more. `said` is what each piece of `sv` says of `f`.
    fn check_refine(&mut self, sv: &Rc<StructV>, f: &str, r: &super::val::Refine, said: &[Option<V>], all: &V) -> R<()> {
        let side = |ev: &mut Ev, range: std::ops::Range<usize>| -> R<Option<V>> {
            let mut acc: Option<V> = None;
            for x in said[range].iter().flatten() {
                acc = Some(match acc {
                    Some(a) => ev.meet(a, x.clone(), Span::call_site())?,
                    None => x.clone(),
                });
            }
            Ok(acc)
        };
        // (what every piece says together, `all`, is in what the two sides say together: when it
        // has a value, so has that, and a right side that is one value is never wider; nothing
        // to work out again)
        if !all.is_never() && said[r.mid..r.end].iter().flatten().all(V::is_value) {
            return Ok(());
        }
        let m = self.cx.mark();
        let found = (|| -> R<Option<(bool, V, V)>> {
            let (Some(a), Some(b)) = (side(self, r.start..r.mid)?, side(self, r.mid..r.end)?) else {
                return Ok(None);
            };
            if a.is_never() || b.is_never() {
                return Ok(None);
            }
            if self.meet(a.clone(), b.clone(), Span::call_site())?.is_never() {
                return Ok(Some((false, a, b)));
            }
            // a value (one not known yet included) is never wider: it fits, or may fit, or not;
            // nor is what is worked out while only the sets fields say are (`declare`), where
            // a `match` stands for a value and is `_`
            let wider = self.declare == 0
                && !b.is_value()
                && self.includes(&a, &b).unwrap_or(false)
                && !self.includes(&b, &a).unwrap_or(true);
            Ok(wider.then_some((true, a, b)))
        })();
        self.cx.reset(m);
        let Some((wider, a_val, b_val)) = found? else {
            return Ok(());
        };
        // how each side writes the field: its one statement about it, as written; else what
        // its statements say together
        let written = |ev: &mut Ev, range: std::ops::Range<usize>, v: &V| -> (String, Option<Span>) {
            let mut stmts = Vec::new();
            for p in &sv.pieces[range.clone()] {
                match p {
                    Piece::Lit { lit, skip, copied, .. } if !skip.contains(f) => {
                        for st in &lit.stmts {
                            if st.left.as_name().is_some_and(|n| n.name == f) {
                                stmts.push((quoted(&st.right), (!*copied).then_some(st.span)));
                            }
                        }
                    }
                    Piece::Given { name, .. } if name == f => stmts.push((String::new(), None)),
                    _ => {}
                }
            }
            match stmts.as_slice() {
                [(text, at)] if !text.is_empty() => (text.clone(), *at),
                _ => (format!("`{}`", ev.set_text(v, 0)), stmts.iter().find_map(|(_, at)| *at)),
            }
        };
        let (a_text, _) = written(self, r.start..r.mid, &a_val);
        let (b_text, b_at) = written(self, r.mid..r.end, &b_val);
        let left = &r.left;
        // the field where it is written in the braces of this `:`; else the `:` itself
        let at = if r.braces { b_at.unwrap_or(r.at) } else { r.at };
        let (bare_l, bare_r) = (left.trim_matches('`'), r.right.trim_matches('`'));
        let whole = format!("`{bare_l}: {bare_r}`");
        let e = if wider {
            let e = Error::new(
                "E-NARROW",
                at,
                format!("{left} says `{f}` is {a_text}, and {b_text} is wider: `:` narrows what is on its left, and may not widen it"),
            )
            .with_because(format!("{whole} refines {left}: what is on the right may say more about `{f}`, not less"));
            if r.braces {
                e.with_help(format!("write a set inside {a_text}, or leave `{f}` out to keep {a_text}"))
            } else {
                e.with_help(format!("the wider set comes first: `{bare_r}: {bare_l}`"))
            }
        } else {
            Error::new(
                "E-NARROW",
                at,
                format!("{left} says `{f}` is {a_text}, and {b_text} is not in it: `:` narrows what is on its left, and nothing would be left"),
            )
            .with_because(format!("{whole} refines {left}: what is on the right may only narrow `{f}`"))
        };
        Err(e)
    }

    /// Whether a condition `a: b` holds: its left is a value like a field's, narrowed by its
    /// right. A left with no value (`value / 0 == 1`) is an empty value, and a struct with
    /// an empty value is empty (section 3), so the condition does not hold, whatever its
    /// right says (`never` lies inside every set, but it is no value).
    pub fn condition_fit(&mut self, a: &V, b: &V, span: Span) -> R<Fit> {
        if a.is_never() {
            return Ok(Fit::No);
        }
        self.fits(a, b, span)
    }

    /// What the condition `c`, `a.b.c: x`, leaves of `v`, the value of `a` (book,
    /// "Conditions"): the values whose `b.c` is in `x`. Where `v` is a struct, that is `v`
    /// with one more piece, `{ b: { c: x } }`, which combines with its others as pieces of one
    /// definition do (narrowing `b` where `v` writes it, adding it where `v` has no `b`), with
    /// `x` read where the condition is written. `None` where the condition can only be checked
    /// (`v` a list, a number or a value not known; `b` a field every value has, which no piece
    /// writes), which it still is. A condition that leaves nothing of a field is told as one
    /// that does not hold.
    pub fn narrow_by_path(&mut self, v: V, c: &ast::Statement, fields: &[&ast::Name], x: V) -> R<Option<V>> {
        let Some((f, rest)) = fields.split_first() else {
            return Ok(Some(x));
        };
        let V::Struct(sv) = &v else {
            return Ok(None);
        };
        if !sv.has(&f.name) {
            // a field the value has without any piece writing it (`len`) is not
            // narrowed by a piece; one it does not have is added, as `{ b: … }` adds it
            self.lenient += 1;
            let has = self.get_field(v.clone(), &f.name, f.span);
            self.lenient -= 1;
            match has {
                Err(e) if e.code == "E-NO-FIELD" => {}
                _ => return Ok(None),
            }
            let mut given = x;
            for g in rest.iter().rev() {
                given = V::Struct(StructV::new(
                    vec![Piece::Given { name: graph_syntax::book::Sym::new(&g.name), val: given }],
                    None,
                    &self.made,
                ));
            }
            let piece = V::Struct(StructV::new(
                vec![Piece::Given { name: graph_syntax::book::Sym::new(&f.name), val: given }],
                None,
                &self.made,
            ));
            return Ok(Some(self.meet(v, piece, c.span)?));
        }
        let field = self.get_field(v.clone(), &f.name, f.span)?;
        let given = if rest.is_empty() {
            if !field.is_never() {
                let m = self.meet(field.clone(), x.clone(), c.span)?;
                if let Some(at) = self.leaves_nothing(&m, &x, 0) {
                    let ast::Left::Condition(l) = &c.left else { unreachable!() };
                    let why = match (at.is_empty(), self.short_value(&field)) {
                        (true, Some(s)) => format!(": {} is `{s}`, but it needs to be in the set {}", quoted(l), quoted(&c.right)),
                        (true, None) => format!(": {} and {} have nothing in common", quoted(l), quoted(&c.right)),
                        (false, _) => format!(": it leaves `{}{at}` with no value", l),
                    };
                    return err(
                        "E-NEVER",
                        c.span,
                        format!("the condition `{}` does not hold{why}", super::condition_text(c)),
                    );
                }
            }
            x
        } else {
            match self.narrow_by_path(field, c, rest, x)? {
                Some(n) => n,
                None => return Ok(None),
            }
        };
        let piece = V::Struct(StructV::new(
            vec![Piece::Given { name: graph_syntax::book::Sym::new(&f.name), val: given }],
            None,
            &self.made,
        ));
        Ok(Some(self.meet(v, piece, c.span)?))
    }

    /// Where `m`, a field met with the struct `x` a condition gives it, has no value: `""`
    /// for `m` itself, `.f.g` for a field the braces of `x` write, read as far as `x` says.
    fn leaves_nothing(&mut self, m: &V, x: &V, depth: usize) -> Option<String> {
        if m.is_never() {
            return Some(String::new());
        }
        let (V::Struct(_), V::Struct(xs)) = (m, x) else {
            return None;
        };
        if depth > 16 {
            return None;
        }
        for n in xs.fields() {
            self.lenient += 1;
            let fm = self.get_field(m.clone(), &n, Span::call_site());
            let fx = self.get_field(x.clone(), &n, Span::call_site());
            self.lenient -= 1;
            match (fm, fx) {
                (Err(e), _) if e.code == "E-NEVER" => return Some(format!(".{n}")),
                (Ok(fm), Ok(fx)) => {
                    if let Some(at) = self.leaves_nothing(&fm, &fx, depth + 1) {
                        return Some(format!(".{n}{at}"));
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// The conditions of a struct value, each worked out in its own piece's scope.
    pub fn struct_conditions(&mut self, sv: &Rc<StructV>) -> R<Vec<(V, V, Span)>> {
        let mut out = Vec::new();
        for i in 0..sv.pieces.len() {
            if let Piece::Lit {
                lit, env, group, ..
            } = &sv.pieces[i]
            {
                if lit.conds.is_empty() {
                    continue;
                }
                let env2 = push_struct(&env, &group, &sv);
                for c in &lit.conds {
                    if let ast::Left::Condition(l) = &c.left {
                        self.lenient += 1;
                        let a = self.eval(l, &env2).and_then(|a| self.need(a, l.span));
                        let b = a.and_then(|a| self.eval(&c.right, &env2).map(|b| (a, b)));
                        self.lenient -= 1;
                        let (a, b) = b?;
                        out.push((a, b, c.span));
                    }
                }
            }
        }
        Ok(out)
    }

    /// A pattern on the left of a statement: the value for one of the names it makes. A
    /// value that does not fit leaves every name in it empty (section 4).
    pub fn pattern_piece(
        &mut self,
        st: &Rc<ast::Statement>,
        name: &str,
        env: &Env,
        memo: bool,
    ) -> R<V> {
        let key = Rc::as_ptr(st) as usize;
        let cached = if memo {
            self.pat_memo.get(&key).cloned()
        } else {
            None
        };
        let (binds, fit) = match cached {
            Some(x) => x,
            None => {
                let ast::Left::Pattern(p) = &st.left else {
                    unreachable!()
                };
                let r = self.eval(&st.right, env)?;
                let mut binds = Vec::new();
                let fit = self.walk(&r, p, env, &mut binds, false)?;
                if memo && self.keeps() {
                    self.pat_memo.insert(key, (binds.clone(), fit));
                }
                (binds, fit)
            }
        };
        let mut v = V::Any;
        for (n, b) in binds {
            if n == name {
                v = self.meet(v, b, st.span)?;
            }
        }
        Ok(match fit {
            Fit::Yes | Fit::Partly => v,
            Fit::No => V::Never,
            Fit::Test(c) => V::Guarded(c, Rc::new(v)),
        })
    }

    // ------------------------------------------------------------------ reading fields

    /// `v.name` (section 3: "A field can be read only when the value is known to have it").
    pub fn get_field(&mut self, v: V, name: &str, span: Span) -> R<V> {
        // a set held as one value (`== S`) is read as the set itself, and so is its field
        let v = v.read();
        let keep = v.clone();
        // (a field of one of the library's definitions, `replace`'s `text_after`, is not a
        // name of the program's)
        let library = matches!(&v, V::Struct(sv) if !written_by_program(sv, name));
        let r = self.get_field_inner(v, name, span).map(V::read);
        // the first field a value is reached through names it (for the Rust that holds it)
        if let (Ok(V::Res(t, _)), false) = (&r, library) {
            self.cx.name_term(*t, name, false);
        }
        // (and so does it the text of a template, a `Str`, given to Rust: `templates.rs`)
        if let (Ok(x @ V::Struct(_)), false, true) = (&r, library, self.for_rust) {
            if let Some(V::Res(t, _)) = self.template_text_quiet(x) {
                self.cx.name_term(t, name, false);
            }
        }
        match r {
            // said once, by the read of the field the message names: a read that reached it
            // through other fields (the library's `sorted` reading `len`) adds nothing
            Err(mut e)
                if e.code == "E-NO-FIELD"
                    && e.message.starts_with("nothing says this")
                    && e.message.ends_with(&format!("a field `{name}`")) =>
            {
                // say what kind of value it is, when that is known: "this list", "this text"
                let kind = self.kind_word(&keep);
                if kind != "value" && kind != "struct" {
                    e.message = e.message.replacen("this value", &format!("this {kind}"), 1);
                }
                // what it has, when that is a short list
                if kind == "struct" && e.because.is_empty() {
                    let mut has: Vec<String> = self.value_shape(&keep).1;
                    has.retain(|f| !graph_syntax::book::is_entry_member(f));
                    has.sort();
                    has.dedup();
                    if !has.is_empty() && has.len() <= 8 {
                        let has: Vec<String> = has.iter().map(|f| format!("`{f}`")).collect();
                        e.because.push(format!("its fields are {}", has.join(", ")));
                    }
                }
                if e.help.is_none() {
                    e.help = self.field_hint(&keep, name);
                }
                Err(e)
            }
            other => other,
        }
    }

    fn get_field_inner(&mut self, v: V, name: &str, span: Span) -> R<V> {
        // a set of floats (`F64`): its field is that of its struct, as the prelude writes it,
        // with what it holds not known (`floats.rs`)
        if let V::Ty(_) = &v {
            if let Some(k) = super::floats::set_fkind(&v) {
                let def = self.float_def(k)?;
                return self.get_field(def, name, span);
            }
        }
        // a list with a member that is a set (`[UInt16; 3]`) is a set of lists: its field is
        // that of a list of it not known yet, as for any other set (below)
        if matches!(v, V::List(_)) && !super::lists::is_list_value(&v) {
            // (every list in it is as long as the members written out: that is its `len`,
            // with no member chosen; `Lexeme.any_of.len`, a list of sets)
            if let (V::List(l), "len") = (&v, name) {
                if l.tail.is_none() {
                    return Ok(V::Val(Value::int(l.items.len() as i64)));
                }
            }
            let m = self.need(v, span)?;
            if super::lists::is_list_value(&m) || matches!(m, V::Res(..)) {
                return self.get_field(m, name, span);
            }
            return self.get_field_of(m, name, span);
        }
        self.get_field_of(v, name, span)
    }

    /// Whether the id `x` is a `Failure`, the library's set of values that say there was no
    /// ordinary answer (OPEN_QUESTIONS 147): asked of the set as written, never of a name.
    pub(crate) fn is_failure_tag(&mut self, x: &Value, span: Span) -> R<bool> {
        let Some(i) = self.lib_by_name.get("Failure").copied() else {
            return Ok(false);
        };
        let set = self.name_value(i)?;
        Ok(self.fits(&V::Val(x.clone()), &set, span)? == Fit::Yes)
    }

    /// Why a walk that ends has no value (`[Item: { words: said[k] } for k in order]`): the
    /// error of the first of its members that has none, worked out one at a time; `None` when
    /// each has one, or when what stops it is something not built yet. Asked only where a read
    /// of the walk has failed already, so a program that builds works nothing more out.
    fn why_walk_has_no_value(&mut self, g: &Rc<Gen>, off: usize, span: Span) -> R<Option<super::Error>> {
        let of_range = matches!(&g.kind, GenKind::For { source: V::Gen(s, _), .. } if matches!(s.kind, GenKind::Count { .. }));
        if !matches!(g.kind, GenKind::For { .. }) || of_range || self.list_ends(&V::Gen(g.clone(), off))? != Some(true) {
            return Ok(None);
        }
        let mut k = 0;
        loop {
            match self.gen_member(g, off + k, span) {
                Ok(Some(_)) => k += 1,
                Ok(None) => return Ok(None),
                Err(e) if e.code != "E-UNSUPPORTED" && e.code != "E-TOO-BIG" => return Ok(Some(e)),
                Err(_) => return Ok(None),
            }
        }
    }

    /// The name of a failure id (`None`, `Missing`, …) that a set of alternatives holds
    /// beside others (`Str | None`, the set of `xs[k]` of a list that arrives).
    fn failure_id_among(&mut self, s: &V, span: Span) -> R<Option<String>> {
        let alts: Vec<V> = match s {
            V::Union(xs) => xs.iter().cloned().collect(),
            V::Choice(_, a, b) => vec![(**a).clone(), (**b).clone()],
            _ => return Ok(None),
        };
        for a in &alts {
            let x = match a {
                V::Val(x @ Value::Tag(..)) => x.clone(),
                V::Union(_) | V::Choice(..) => match self.failure_id_among(a, span)? {
                    Some(shown) => return Ok(Some(shown)),
                    None => continue,
                },
                _ => continue,
            };
            if self.is_failure_tag(&x, span)? {
                let Value::Tag(d, _) = &x else { unreachable!() };
                return Ok(Some(d.name.to_string()));
            }
        }
        Ok(None)
    }

    /// The name of a failure struct (`Err`, a parse's `ParseFailure`, a program's kind that
    /// narrows `Failure`) that `v` may be, when it may also be something that is no failure:
    /// a value nothing reads into before a `match` takes it apart (OPEN_QUESTIONS 147).
    fn failure_struct_among(&mut self, v: &V, span: Span) -> R<Option<String>> {
        fn alternatives(v: &V, out: &mut Vec<V>) {
            match v {
                V::Union(xs) => xs.iter().for_each(|x| alternatives(x, out)),
                V::Choice(_, a, b) => {
                    alternatives(a, out);
                    alternatives(b, out);
                }
                V::Guarded(_, x) => alternatives(x, out),
                other => out.push(other.clone()),
            }
        }
        let mut alts = Vec::new();
        alternatives(v, &mut alts);
        if !alts.iter().any(|a| matches!(a, V::Struct(_))) {
            return Ok(None);
        }
        let Some(i) = self.lib_by_name.get("Failure").copied() else {
            return Ok(None);
        };
        let set = self.name_value(i)?;
        let (mut failure, mut other) = (None, false);
        for a in &alts {
            let fit = match a {
                V::Struct(_) | V::Val(_) => self.fits(a, &set, span)?,
                _ => Fit::No,
            };
            match (fit, a) {
                (Fit::Yes, V::Struct(_)) if failure.is_none() => failure = Some(a.clone()),
                (Fit::Yes, _) => {}
                _ => other = true,
            }
        }
        match (failure, other) {
            (Some(f), true) => {
                // (the definition the failure is, as written, else the one it is built from)
                let mut named = None;
                if let V::Struct(sv) = &f {
                    let keys = sv.lit_keys();
                    for d in self.defs.clone() {
                        if let DefState::Done(V::Struct(dv)) = &*d.state.borrow() {
                            if !keys.is_empty() && dv.lit_keys() == keys {
                                named = Some(d.name.to_string());
                                break;
                            }
                        }
                    }
                }
                let named = named.unwrap_or_else(|| self.kind_name(&f));
                Ok(Some(if named == "a struct" { "a `Failure`".to_string() } else { format!("`{named}`") }))
            }
            _ => Ok(None),
        }
    }

    /// A read of `.name` of a value one of whose alternatives is a failure struct (`Err: {
    /// error }`, a program's own kind) beside one that is no failure, refused as a read of a
    /// value that may be `None` is (the failure ids are refused where the read reaches them).
    fn no_failure_struct_read(&mut self, v: &V, name: &str, span: Span) -> R<()> {
        if self.declare > 0 || name == "repr" || name == "display" || super::view::NOTATION.contains(&name) {
            return Ok(());
        }
        match self.failure_struct_among(v, span)? {
            Some(shown) => err("E-MAY-FAIL", span, format!("`.{name}` reads a value that may be {shown}")),
            None => Ok(()),
        }
    }

    /// `.name` of an alternative of a choice or union whose alternatives were found to hold
    /// no failure beside what is none (`no_failure_struct_read`): an alternative that is a
    /// choice or union is not asked again (its alternatives are some of those). Nothing is
    /// worked out between here and its `get_field_of`, which takes the note.
    fn field_of_alternative(&mut self, v: V, name: &str, span: Span) -> R<V> {
        self.alternatives_checked = matches!(v, V::Choice(..) | V::Union(_));
        let r = self.get_field(v, name, span);
        self.alternatives_checked = false;
        r
    }

    fn get_field_of(&mut self, v: V, name: &str, span: Span) -> R<V> {
        // (taken at once: it is about this value only)
        let checked = std::mem::take(&mut self.alternatives_checked);
        // a field of any value is any value (the members of the rest of a list asked again
        // while it is worked out, `[s, .._]`, and their fields)
        if matches!(v, V::Any) {
            return Ok(V::Any);
        }
        // (and while only the sets fields say are asked, `declare`, of a value of no set said,
        // what a `match` stands for there: as `not` and the operators read it, `ops.rs`)
        if self.declare > 0 && matches!(&v, V::Res(_, s) if matches!(**s, V::Any)) {
            return Ok(V::Any);
        }
        // nothing reads into a `Failure` (OPEN_QUESTIONS 147: no silent absence): a field of
        // `None`, or of a value one of whose alternatives is `None`, does not build, and the
        // program matches it first or gives a default with `or`. The fields the library gives
        // every value (`repr`, the operators) are its own still
        let tag = match &v {
            _ if name == "repr" || name == "display" || super::view::NOTATION.contains(&name) => None,
            V::Val(x @ Value::Tag(..)) => Some(x.clone()),
            V::Res(_, s) => match &**s {
                V::Val(x @ Value::Tag(..)) => Some(x.clone()),
                _ => None,
            },
            _ => None,
        };
        if let Some(x) = tag {
            if self.is_failure_tag(&x, span)? {
                let Value::Tag(d, _) = &x else { unreachable!() };
                let shown = d.name.to_string();
                return err(
                    "E-MAY-FAIL",
                    span,
                    format!("`.{name}` reads a value that may be `{shown}`"),
                );
            }
        }
        // the same of a value not known whose set may be a failure id beside other values
        // (`xs[k]` of a list that arrives, `T | None`): its read reaches the failure as the
        // program runs, so it is refused here, as a read of the union itself is where it
        // reaches its `None`
        if let V::Res(_, s) = &v {
            if name != "repr" && name != "display" && !super::view::NOTATION.contains(&name) && self.declare == 0 {
                if let Some(shown) = self.failure_id_among(s, span)? {
                    return err("E-MAY-FAIL", span, format!("`.{name}` reads a value that may be `{shown}`"));
                }
            }
        }
        // every list ends (section 8), so the `len` of a list in `List` is a whole number:
        // the set of the `len`s of every list is `Nat`
        if name == "len" && self.every_list(&v)?.is_some() {
            return Ok(V::Ty(range(Some(rat(0)), None, true)));
        }
        // a union's own field (the prelude's `Union`): its alternatives, in the order they are
        // written, each the set itself, as a list's own fields are `first`, `rest` and `len`.
        // Its other fields are read through the alternatives (below). A value not known whose
        // set is a union is one of the alternatives, seen through them (`view`), and has no
        // `any_of` of its own
        // (each held as one value, OPEN_QUESTIONS 1 (a): the list holds the sets themselves,
        // and a read of a member is that set)
        if let (V::Union(alts), "any_of") = (&v, name) {
            return Ok(self.make_list(alts.iter().map(|a| a.clone().held()).collect(), None));
        }
        // the other fields the prelude's `Union` writes (`id`, the kind's, and `has`), read
        // from its struct given the alternatives (`setkinds.rs`)
        if let V::Union(alts) = &v {
            let alts = alts.clone();
            if let Some(x) = self.union_own_field(&alts, name, span)? {
                return Ok(x);
            }
        }
        // a record the library's `List` made is the list it is (`[a, b]` is short for `List:
        // { len: 2, self[0]: a, self[1]: b }`): its fields are those of the list kept as its
        // members
        // (what it holds, its `len` and its entries, is read from the record itself)
        let holds = name == "len" || name == "self" || graph_syntax::book::is_entry_member(name);
        if let (V::Struct(sv), false) = (&v, holds) {
            let sv = sv.clone();
            if self.struct_is_list(&sv)? && self.struct_is_plain_list(&sv)? {
                if let Some(l) = self.struct_list_value(&sv, span)? {
                    return self.get_field(l, name, span);
                }
            }
        }
        // a template is a `Str`: it has a text's fields besides its own (`templates.rs`)
        if let V::Struct(sv) = &v {
            if !sv.has(name) && super::templates::is_template(sv) {
                let t = self.template_text(&v, span)?.unwrap_or(V::Never);
                return self.get_field(t, name, span);
            }
        }
        // `fields`: the struct's fields seen as entries, the one member the core gives every
        // struct (OPEN_QUESTIONS 159, `entries.rs`)
        if name == super::entries::FIELDS {
            match &v {
                V::Struct(sv) => return Ok(V::Fields(sv.clone())),
                V::Fields(_) => {
                    return err("E-NO-FIELD", span, "`s.fields` is a struct's fields seen as entries, and has no `fields` of its own")
                }
                _ => {}
            }
        }
        if let V::Fields(_) = &v {
            return Err(super::Error::new(
                "E-NO-FIELD",
                span,
                format!("`s.fields` is a struct's fields seen as entries, and has no field `{name}`"),
            )
            .with_help(format!("read the field itself, `s.{name}`, or one by a name worked out, `s.fields[k]`")));
        }
        if let Some(x) = self.library_value_field(&v, name, span)? {
            return Ok(x);
        }
        // a member a statement whose path begins with a pattern gives a value that is no
        // struct, `(t: Str).lines: …` (`owners.rs`)
        if let Some(x) = self.owner_member_of_value(&v, name, span)? {
            return Ok(x);
        }
        match v {
            // a set made with `in` from a list that ends: `len` counts its members (section 8)
            // a set made from a list keeps its members as data: a list of them, each once, in
            // the order they first come (section 8)
            V::Listed(l) if name == "members" => self.listed_members(&l, span),
            V::Listed(l) if name == "len" => {
                // a range is counted from its ends, not laid out
                if matches!(l.list, V::Gen(..)) {
                    return self.list_len(&l.list, span);
                }
                let ms = self.listed_members(&l, span)?;
                self.get_field(ms, "len", span)
            }
            V::Listed(l) => self.get_field(l.members.clone(), name, span),
            V::Map(m) => self.map_field(&m, name, span),
            V::Gen(g, off) => self.gen_field(&g, off, name, span),
            // a struct with an empty field is empty (`strict.rs`)
            V::Struct(sv) => self.read_struct_field(sv, name, span),
            // a list with an empty member or rest is empty (`strict.rs`)
            V::List(l) => match self.need_list(V::List(l), span)? {
                V::List(l) => self.list_field(&l, name, span),
                V::Guarded(c, x) => match &*x {
                    V::List(l) => {
                        let v = self.list_field(l, name, span)?;
                        Ok(guard(c, v))
                    }
                    _ => Ok(V::Never),
                },
                _ => Ok(V::Never),
            },
            V::Choice(c, a, b) => {
                if !checked {
                    self.no_failure_struct_read(&V::Choice(c, a.clone(), b.clone()), name, span)?;
                }
                let x = self.field_of_alternative((*a).clone(), name, span)?;
                let y = self.field_of_alternative((*b).clone(), name, span)?;
                Ok(self.choice(c, x, y))
            }
            V::Guarded(c, x) => {
                let y = self.get_field((*x).clone(), name, span)?;
                Ok(guard(c, y))
            }
            V::Union(alts) => {
                if !checked {
                    self.no_failure_struct_read(&V::Union(alts.clone()), name, span)?;
                }
                let mut out = Vec::new();
                for a in alts.iter() {
                    out.push(self.field_of_alternative(a.clone(), name, span)?);
                }
                Ok(V::union(out))
            }
            V::Never => {
                // the value of an operator neither of whose sides has a value: said so
                let why = match (&self.never_why, self.lenient) {
                    (Some(w), 0) => format!(": {w}"),
                    _ => String::new(),
                };
                self.empty_needed::<()>(
                    span,
                    format!("`.{name}` reads a value whose set is empty{why}"),
                )?;
                Ok(V::Never)
            }
            V::Lazy(i) => match self.resolve_lazy(i)? {
                Some(v) => self.get_field(v, name, span),
                None => err(
                    "E-NEVER",
                    span,
                    format!("`.{name}` reads a value that mentions itself"),
                ),
            },
            V::Res(t, s) => match &*s {
                V::Struct(_) | V::List(_) | V::Union(_) => {
                    let w = self.view(t, (*s).clone())?;
                    if matches!(w, V::Res(..)) {
                        self.scalar_field(w, name, span)
                    } else {
                        self.get_field(w, name, span)
                    }
                }
                V::Rec(fs) => match fs.iter().find(|(f, _)| f == name) {
                    Some((_, fs_)) => {
                        self.make_member(fs_.clone(), Origin::Field(t, Value::kw(name)))
                    }
                    None => err(
                        "E-NO-FIELD",
                        span,
                        format!("nothing says this value has a field `{name}`"),
                    ),
                },
                V::Inter(parts) => {
                    // a field known from any of the sets it is in
                    for p in parts.iter() {
                        if matches!(p, V::Struct(_) | V::Rec(_) | V::List(_)) {
                            return self.get_field(V::Res(t, Rc::new(p.clone())), name, span);
                        }
                    }
                    self.scalar_field(V::Res(t, s.clone()), name, span)
                }
                // a set that has a value only where a test holds: its field is the set's,
                // where it has one
                V::Guarded(_, x) => self.get_field(V::Res(t, x.clone()), name, span),
                // a walk that ends but was left to be read a member at a time (`walk_list`,
                // when a member failed where it was made), needed whole and so seen as a value
                // of the walk's set, which has no fields: where its read fails, the member that
                // has no value says why (a row given a value that may be `None`)
                V::Gen(g, off) => match self.scalar_field(V::Res(t, s.clone()), name, span) {
                    Err(e) if e.code == "E-NO-FIELD" => {
                        let (g, off) = (g.clone(), *off);
                        Err(self.why_walk_has_no_value(&g, off, span)?.unwrap_or(e))
                    }
                    r => r,
                },
                _ => self.scalar_field(V::Res(t, s.clone()), name, span),
            },
            V::Any => err(
                "E-NO-FIELD",
                span,
                format!("nothing says this value has a field `{name}`"),
            ),
            V::Rec(fs) => match fs.iter().find(|(f, _)| f == name) {
                Some((_, x)) => Ok(x.clone()),
                None => err(
                    "E-NO-FIELD",
                    span,
                    format!("nothing says this value has a field `{name}`"),
                ),
            },
            // a set (`Str`, `[UInt16; <= 8]`, `[Int32, Str; _]`): its field is that of some
            // member not known yet, read as any value's field is (section 6, "What is looked
            // at is what is known"); the member is a list, a struct or a scalar as the set says
            other => match self.need(other, span)? {
                m @ V::Res(..) => self.get_field(m, name, span),
                m => self.scalar_field(m, name, span),
            },
        }
    }

    fn list_field(&mut self, l: &Rc<ListV>, name: &str, span: Span) -> R<V> {
        match name {
            "len" => {
                if l.tail.is_none() {
                    return Ok(V::Val(Value::int(l.items.len() as i64)));
                }
                self.list_len(&V::List(l.clone()), span)
            }
            _ => match self.library_list_field(&V::List(l.clone()), name, span)? {
                Some(v) => Ok(v),
                None => self.library_field(name, span),
            },
        }
    }

    fn library_field(&mut self, name: &str, span: Span) -> R<V> {
        match name {
            "show" | "sum" | "min" | "max" | "sorted" | "reversed" | "trim"
            | "upper" | "lower" | "chars" | "int" => {
                unsupported(span, &format!("the library's `.{name}` (section 10)"))
            }
            _ => err(
                "E-NO-FIELD",
                span,
                format!("nothing says this value has a field `{name}`"),
            ),
        }
    }

    /// `x[k]`: the entry of `x` at `k` (OPEN_QUESTIONS 159): of a struct, what it writes
    /// (`entries.rs`); of a list, the member at a position, `rest` `i` times, then `first`.
    pub fn index(&mut self, b: V, i: V, span: Span) -> R<V> {
        // a member that is a set held as one value (`[== Rational, …][0]`) is read as the set
        self.index_held(b, i, span).map(V::read)
    }

    fn index_held(&mut self, b: V, i: V, span: Span) -> R<V> {
        let i = self.need(i, span)?;
        // a field's name written as a template is the text it is (`templates.rs`)
        let i = self.as_text(i, span)?;
        // a value read by its entries, not by position: a struct that is no list, a map,
        // `s.fields` (`entries.rs`, OPEN_QUESTIONS 159)
        if let Some(v) = self.read_entry(&b, &i, span)? {
            return Ok(v);
        }
        // a list not known when compiling: a position read as the program runs
        if let V::Res(t, set) = &b {
            if let Some(v) = self.range_member(*t, &i, span)? {
                return Ok(v);
            }
            if self.res_member_set(set).is_some() {
                let (t, set) = (*t, set.clone());
                return self.res_index(t, &set, &i, span);
            }
            // a list made of parts from Rust: read where the position is kept
            if let Some(l) = super::listsets::layout_of(set) {
                let t = *t;
                return match &i {
                    V::Val(Value::Num(r)) if crate::value::is_whole(r) && !num_traits::Signed::is_negative(&**r) => {
                        let k = num_traits::ToPrimitive::to_usize(r.numer()).unwrap_or(usize::MAX);
                        self.layout_index(t, &l, k, span)
                    }
                    _ => super::eval::unsupported(span, "a position that is a set of many positions, in a list made of parts"),
                };
            }
        }
        let k = match &i {
            V::Val(Value::Num(r)) if crate::value::is_whole(r) => r.clone(),
            V::Never => return Ok(V::Never),
            V::Val(_) => return err("E-NO-FIELD", span, "a position is a whole number"),
            _ => {
                if matches!(b, V::Gen(..)) && self.list_ends(&b)? == Some(false) {
                    return self.endless_at(&b, i, span);
                }
                return self.index_unknown(b, i, span);
            }
        };
        // a position below 0 counts from the end: `xs[-1]` is the last member, `xs[-2]` the
        // one before (section 4, Lists)
        if num_traits::Signed::is_negative(&*k) {
            return self.index_from_end(b, num_rational::BigRational::clone(&k), span);
        }
        let n = num_traits::ToPrimitive::to_usize(k.numer()).unwrap_or(usize::MAX);
        // a member of a list kept as members is read where it is, not by walking `rest` a
        // step at a time (the list is needed first, as reading `first` needs it)
        if matches!(&b, V::List(l) if n < l.items.len()) {
            if let V::List(l) = self.need_list(b.clone(), span)? {
                if n < l.items.len() {
                    return Ok(l.items[n].clone());
                }
            }
        }
        self.member_or_none(b, n, span)
    }

    /// The library's `None`: what a position past either end of a list is.
    pub fn none_value(&mut self) -> V {
        match self.library_tag("None") {
            Some(n) => V::Val(n),
            None => V::Never,
        }
    }

    /// `xs[k]` with `k` below 0: the member `-k` from the end, `xs[xs.len + k]`, or `None`
    /// when the list is shorter than that.
    fn index_from_end(&mut self, b: V, k: num_rational::BigRational, span: Span) -> R<V> {
        if self.list_ends(&b)? == Some(false) {
            return err("E-NO-END", span, "a position below 0 counts from the end, and this list has no end")
                .map_err(|e: Error| e.with_because("every read ends (section 8)").with_help("count from the start: `xs[i]` with `i` at least 0"));
        }
        if let Some(items) = self.list_items(&b, span)? {
            let len = items.len() as i64;
            let j = len + num_traits::ToPrimitive::to_i64(k.numer()).unwrap_or(i64::MIN / 2);
            if j < 0 {
                return Ok(self.none_value());
            }
            return Ok(items[j as usize].clone());
        }
        // a list whose length is known only as the program runs: its length, then the
        // position counted from the start
        let len = self.get_field(b.clone(), "len", span)?;
        let j = self.arith(ast::BinOp::Add, len, V::Val(Value::Num(std::rc::Rc::new(k))), span)?;
        if let V::Val(Value::Num(r)) = &j {
            if num_traits::Signed::is_negative(&**r) {
                return Ok(self.none_value());
            }
        }
        self.index(b, j, span)
    }

    /// The member at position `n` of a list, or `None` where the list ends before it: `rest`
    /// `n` times, then `first`, each step asking whether the list there is empty.
    fn member_or_none(&mut self, b: V, n: usize, span: Span) -> R<V> {
        let mut cur = b;
        let mut n = n;
        loop {
            match &cur {
                V::List(l) if n < l.items.len() => return Ok(l.items[n].clone()),
                V::List(l) if l.tail.is_none() => return Ok(self.none_value()),
                // past the members kept, in the list after them (unless that is the list
                // itself: a list that is only its own rest has no member)
                V::List(l) => {
                    let l = l.clone();
                    let t = l.tail.clone().unwrap();
                    let next = self.settle_list(&t)?;
                    if l.items.is_empty() && matches!(&next, V::List(l2) if Rc::ptr_eq(&l, l2)) {
                        return Ok(self.none_value());
                    }
                    n -= l.items.len();
                    cur = next;
                    continue;
                }
                // a list worked out a member at a time: that member, worked out
                V::Gen(g, off) => {
                    let (g, off) = (g.clone(), *off);
                    return Ok(match self.gen_member(&g, off + n, span)? {
                        Some(x) => x,
                        None => self.none_value(),
                    });
                }
                V::Choice(c, x, y) => {
                    let (c, x, y) = (*c, (**x).clone(), (**y).clone());
                    let a = self.member_or_none(x, n, span)?;
                    let e = self.member_or_none(y, n, span)?;
                    return Ok(self.choice(c, a, e));
                }
                V::Guarded(c, x) => {
                    let (c, x) = (*c, (**x).clone());
                    let a = self.member_or_none(x, n, span)?;
                    return Ok(guard(c, a));
                }
                // a list that arrives: the position is read as the program runs
                V::Res(_, set) if self.res_member_set(set).is_some() => {
                    return self.index(cur.clone(), V::Val(Value::int(n as i64)), span);
                }
                _ => {}
            }
            // the empty list has no member at any position
            if let Some(empty) = self.list_pattern_shape(0, false, span)? {
                match self.fits(&cur, &empty, span)? {
                    Fit::Yes => return Ok(self.none_value()),
                    Fit::Test(c) if !matches!(cur, V::List(_)) => {
                        // empty or not as the program runs: `None`, or the member of the
                        // list seen as one that is not empty
                        let none = self.none_value();
                        let shape = self.list_pattern_shape(1, true, span)?.unwrap_or(V::Any);
                        let full = self.narrow(&cur, &shape, span)?;
                        let member = if n == 0 {
                            self.get_field(full, "first", span)?
                        } else {
                            let r = self.get_field(full, "rest", span)?;
                            self.member_or_none(r, n - 1, span)?
                        };
                        return Ok(self.choice(c, none, member));
                    }
                    _ => {}
                }
            }
            if n == 0 {
                return self.get_field(cur, "first", span);
            }
            cur = self.get_field(cur, "rest", span)?;
            n -= 1;
        }
    }

    // ------------------------------------------------------------------ values where needed

    /// An empty set where a value is needed: an error, or, while a field is worked out, an
    /// empty field (the error comes where the field is needed).
    /// Why the field `f` of `sv` is empty, when that was said (`field_why`), and with it the
    /// field; `any` also takes another field of `sv` said so.
    pub(crate) fn field_said(&self, sv: &Rc<StructV>, f: &str, any: bool) -> Option<(String, String)> {
        let at = Rc::as_ptr(sv) as usize;
        let alive = |w: &std::rc::Weak<StructV>| w.upgrade().is_some_and(|x| Rc::ptr_eq(&x, sv));
        if let Some((w, why)) = self.field_why.get(&(at, f.to_string())) {
            if alive(w) {
                return Some((f.to_string(), why.clone()));
            }
        }
        if !any {
            return None;
        }
        self.field_why.iter().find(|((p, _), (w, _))| *p == at && alive(w)).map(|((_, g), (_, why))| (g.clone(), why.clone()))
    }

    pub fn empty_needed<T: Default>(&mut self, span: Span, msg: impl Into<String>) -> R<T> {
        if self.lenient > 0 {
            Ok(T::default())
        } else {
            err("E-NEVER", span, msg)
        }
    }

    /// The value of `v`, where a value is needed (read, worked out from): it must be known
    /// not to be empty (section 3). A set of many values stands for one member of it, not
    /// known when compiling.
    pub fn need(&mut self, v: V, span: Span) -> R<V> {
        match v {
            V::Never => {
                self.empty_needed::<()>(span, "this has no value: its set is empty")?;
                Ok(V::Never)
            }
            V::Lazy(i) => match self.resolve_lazy(i)? {
                Some(v) => self.need(v, span),
                None => {
                    self.empty_needed::<()>(
                        span,
                        "this value needs itself: nothing is worked out from itself",
                    )?;
                    Ok(V::Never)
                }
            },
            V::Guarded(c, x) => {
                if self.cx.prove(c) == crate::facts::V3::Yes {
                    return self.need((*x).clone(), span);
                }
                if self.lenient > 0 {
                    let y = self.need((*x).clone(), span)?;
                    return Ok(guard(c, y));
                }
                if let Some(e) = self.guard_may_fail(c, span)? {
                    return Err(e);
                }
                err(
                    "E-NEVER",
                    span,
                    "this may have no value: its set may be empty (narrow it with a `match`)",
                )
            }
            V::Val(_) | V::Res(..) | V::Choice(..) | V::Map(_) | V::Held(_) => Ok(v),
            // a struct with an empty field is empty (`strict.rs`)
            V::Struct(sv) => self.need_struct(sv, span),
            // a list value, also one whose rest is itself (`xs: [1, ..xs]`)
            V::List(_) if super::lists::is_list_value(&v) => self.need_list(v, span),
            // a list described with no end: each member is worked out where it is read
            V::Gen(..) if self.list_ends(&v)? == Some(false) => Ok(v),
            // the chars of a text: a list whose every member is a one-char text (`texts.rs`)
            V::Gen(ref g, _) if matches!(g.kind, GenKind::Chars(_)) => Ok(v),
            // the members of a list kept as members, from a position on (its `rest`, `lists.rs`):
            // it has a value when the list does, which is needed once
            V::Gen(ref g, _) if matches!(&g.kind, GenKind::Of { list } if list.tail.is_none()) => {
                let GenKind::Of { list } = &g.kind else { unreachable!() };
                let k = Rc::as_ptr(list) as usize;
                if self.full_lists.get(&k).is_some_and(|w| w.strong_count() > 0) {
                    return Ok(v);
                }
                let list = list.clone();
                match self.need_list(V::List(list.clone()), span)? {
                    V::List(_) => {
                        self.full_lists.insert(k, Rc::downgrade(&list));
                        let mut mark = self.cache_marks[5];
                        prune_dead(&mut self.full_lists, |w| w.strong_count() > 0, &mut mark);
                        self.cache_marks[5] = mark;
                        Ok(v)
                    }
                    V::Guarded(c, _) => Ok(guard(c, v)),
                    _ => Ok(V::Never),
                }
            }
            other => {
                // a name of the file an exported struct reads as a value (`ExportReads`)
                if let Some(er) = &mut self.export_reads {
                    let at = own_ptr(&other);
                    if let Some((_, i, _, orig)) = er.sets.iter().find(|x| Some(x.0) == at).cloned() {
                        let name = self.defs[i].name.clone();
                        let er = self.export_reads.as_mut().unwrap();
                        let through = er.through.clone();
                        if !er.unlisted.iter().any(|x| x.0 == name && x.1 == through) {
                            er.unlisted.push((name.clone(), through, span));
                        }
                        let inst = er.inst;
                        return self.make_member(orig, Origin::Field(inst, Value::kw(&name)));
                    }
                }
                let name = own_ptr(&other).and_then(|p| self.top_reads.get(&p)).map(|i| self.defs[*i].name.clone());
                let m = self.make_member(other, Origin::Sym)?;
                if let (Some(n), Some(t)) = (name, self.term_of(&m)) {
                    self.sym_names.insert(t, n);
                }
                Ok(m)
            }
        }
    }

    /// `choice(c, a, b)` with the plain cases folded.
    pub fn choice(&mut self, c: TermId, a: V, b: V) -> V {
        if let Some(k) = self.cx.term_const_bool(c) {
            return if k { a } else { b };
        }
        // inside the first, `c` holds; inside the second, it does not
        let a = match a {
            V::Choice(c2, x, _) if c2 == c => (*x).clone(),
            other => other,
        };
        let b = match b {
            V::Choice(c2, _, y) if c2 == c => (*y).clone(),
            other => other,
        };
        match (&a, &b) {
            (V::Never, V::Never) => V::Never,
            (V::Never, _) => {
                let n = self.cx.not_term(c);
                guard(n, b)
            }
            (_, V::Never) => guard(c, a),
            (V::Val(x), V::Val(y)) if super::ops::same_value(x, y) => a,
            (V::Res(x, _), V::Res(y, _)) if x == y => a,
            _ => V::Choice(c, Rc::new(a), Rc::new(b)),
        }
    }
}

pub fn guard(c: TermId, v: V) -> V {
    match v {
        V::Never => V::Never,
        other => V::Guarded(c, Rc::new(other)),
    }
}

/// Whether a set is of structs or lists (its members are told apart by which one they are).
pub fn structural(v: &V) -> bool {
    matches!(v, V::Struct(_) | V::List(_) | V::Rec(_))
}

impl Ev {
    /// `quoted(e)`, worked out once for each expression of the source (by its address, as
    /// `lits` knows a literal): `A: B` notes how `A` is written each time it is worked out.
    pub fn quoted_of(&self, e: &ast::Expr) -> Rc<str> {
        let key = e as *const ast::Expr as usize;
        if let Some(q) = self.quoted_memo.borrow().get(&key) {
            return q.clone();
        }
        let q: Rc<str> = quoted(e).into();
        self.quoted_memo.borrow_mut().insert(key, q.clone());
        q
    }
}

/// An expression as written, in backticks, cut short when it is long.
pub fn quoted(e: &ast::Expr) -> String {
    // as written, when the place's text is the expression (the writer puts parentheses
    // around every operator group: `(Int: (>= -128)): (<= 127)`)
    let tree = e.to_string();
    let bare = |t: &str| -> String { t.chars().filter(|c| !c.is_whitespace() && *c != '(' && *c != ')').collect() };
    let text = match e.span.source_text() {
        Some(src) if bare(&src) == bare(&tree) => src,
        _ => tree,
    };
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    // the writer puts parentheses around anything with an operator in it: not the outermost
    let text = match text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        Some(inner) if balanced(inner) => inner.to_string(),
        _ => text,
    };
    if text.chars().count() > 60 {
        let head: String = text.chars().take(57).collect();
        format!("`{head}…`")
    } else {
        format!("`{text}`")
    }
}

/// Whether every `)` in `text` closes a `(` opened in it (texts in quotes are not looked into,
/// which can only make this say no, and then the parentheses are kept).
fn balanced(text: &str) -> bool {
    let mut depth = 0i32;
    for c in text.chars() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

fn def_span(s: &Source) -> Span {
    match s {
        Source::Stmt(st) | Source::Pat(st) => st.span,
    }
}

impl Default for V {
    fn default() -> V {
        V::Never
    }
}

/// Whether a scope is inside the library's own (`prelude.graph`).
/// Whether a struct value is made of one of the library's definitions (`replace: { … }`):
/// its field names are the library's, not the program's.
impl Ev {
    /// Names the term a value is when Rust works it out (`Cx::name_term`): the value itself,
    /// or the map a choice gives when it gives one (`match { … } { NotUnique => {}, m => m }`,
    /// `menu.at`): the map is that field's whatever else the choice gives.
    pub(crate) fn name_terms_of(&mut self, v: &V, name: &str, weak: bool) {
        match v {
            V::Res(t, _) => self.cx.name_term(*t, name, weak),
            V::Map(m) => self.cx.name_term(m.term, name, weak),
            V::Choice(..) | V::Guarded(..) => {
                let mut maps = Vec::new();
                let mut stack = vec![v];
                while let Some(v) = stack.pop() {
                    match v {
                        V::Map(m) => maps.push(m.term),
                        V::Choice(_, a, b) => stack.extend([&**a, &**b]),
                        V::Guarded(_, a) => stack.push(&**a),
                        _ => {}
                    }
                }
                if let [m] = maps.as_slice() {
                    self.cx.name_term(*m, name, weak);
                }
            }
            _ => {}
        }
    }
}

/// The error of a read `base.name` as the program writes it (`field_read`): "nothing says
/// `point` (a struct) has a field `z`".
pub(crate) fn read_error(mut e: Error, base: &ast::Expr, name: &ast::Name, is_failure: bool) -> Error {
    if e.code == "E-MAY-FAIL" && e.at.start() == name.span.start() {
        return may_fail_read(e, base, &name.name, is_failure);
    }
    let lead = "nothing says this ";
    let tail = format!(" has a field `{}`", name.name);
    if e.code == "E-NO-FIELD" && e.message.starts_with(lead) && e.message.ends_with(&tail) && e.at.start() == name.span.start() {
        let kind = &e.message[lead.len()..e.message.len() - tail.len()];
        let q = quoted(base);
        if !q.ends_with("…`") {
            e.message = format!("nothing says {q} ({}) has a field `{}`", article(kind), name.name);
        }
    }
    e
}

/// Whether field `f` of the struct is the program's own: written by the program (a
/// statement of one of its pieces outside the library) and by none of the library's
/// definitions (`db` of `UserProfile: Component: { db: … }`, not `from` of `get: { from: … }`).
/// Its name is then the program's.
fn written_by_program(sv: &StructV, f: &str) -> bool {
    let written = |lib: bool| {
        sv.pieces.iter().any(|p| match p {
            Piece::Lit { lit, skip, env, .. } => lit.written.contains(f) && !skip.contains(f) && in_library(env) == lib,
            Piece::Provided { name, .. } => lib && name == f,
            _ => false,
        })
    };
    written(false) && !written(true)
}

pub fn in_library(env: &Env) -> bool {
    env.root == Root::Library
}

/// The error of a read into a value that may be a `Failure` (`E-MAY-FAIL`, OPEN_QUESTIONS
/// 147), told with the value as the program writes it and the `match` to write.
fn may_fail_read(mut e: Error, base: &ast::Expr, field: &str, is_failure: bool) -> Error {
    let failure = e
        .message
        .rsplit_once("may be ")
        .map(|(_, f)| f.to_string())
        .unwrap_or_else(|| "a `Failure`".to_string());
    let q = quoted(base);
    let quiet = q.ends_with("…`");
    let what = if quiet { "a value".to_string() } else { q.clone() };
    e.message = if is_failure {
        format!("`.{field}` reads {what}, which is {failure}")
    } else {
        format!("`.{field}` reads {what}, which may be {failure}")
    };
    e.because.push("nothing reads into a value that may be a `Failure` (`None`, `Missing`, `Err`, …) before a `match` takes it apart: no silent absence".to_string());
    let bare = if failure.starts_with('`') { failure.trim_matches('`') } else { "Failure" };
    let subject = if quiet { "it".to_string() } else { q.trim_matches('`').to_string() };
    if is_failure {
        return e.with_help(format!("`{bare}` has no fields: read `.{field}` where the value is no `Failure`"));
    }
    e.with_help(format!(
        "match it first: `match {subject} {{ {bare} => …, v => v.{field} }}`, or give a default in its place with `or`"
    ))
}

/// The error of an operator one of whose sides may be a `Failure` (`E-MAY-FAIL`, OPEN_QUESTIONS
/// 147): `xs.first + 1` with `xs.first` maybe `None`, told as a read into it is.
fn operand_may_fail(at: Span, op: &ast::BinOp, side: &ast::Expr, failure: &str) -> Error {
    let q = quoted(side);
    let subject = q.trim_matches('`').to_string();
    Error::new(
        "E-MAY-FAIL",
        at,
        format!("`{}` works on {q}, which may be `{failure}`", op.text()),
    )
    .with_because("nothing works on a value that may be a `Failure` (`None`, `Missing`, `Err`, …) before a `match` takes it apart: no silent absence")
    .with_help(format!(
        "match it first: `match {subject} {{ {failure} => …, v => … }}`, or give a default in its place with `or`"
    ))
}

/// "a struct", "an input": the kind of value with its article.
fn article(kind: &str) -> String {
    match kind.chars().next() {
        Some('a' | 'e' | 'i' | 'o' | 'u') => format!("an {kind}"),
        _ => format!("a {kind}"),
    }
}


/// A value of a name of the file that an exported struct reads as one value of it: a set of
/// many values (`n: Int32;`, `xs: [UInt16; <= 8]`, `level: in 1..=5`, `shape: Circle |
/// Square`), not a struct definition or a value known.
pub fn is_value_set(v: &V) -> bool {
    match v {
        V::Ty(_) | V::Num(_) | V::Cmp(..) | V::Sect(_) | V::Regex(_) | V::Listed(_) | V::ListSet(_) | V::Seq(_) | V::Rec(_) => true,
        V::Inter(xs) | V::Union(xs) => xs.iter().all(|x| is_value_set(x) || matches!(x, V::Val(_) | V::Struct(_) | V::List(_))),
        _ => false,
    }
}

impl Ev {
    /// The name of the file whose copy (`own_copy`) `v` is, read by the exported struct
    /// being lowered.
    pub fn export_read_of(&self, v: &V) -> Option<usize> {
        let er = self.export_reads.as_ref()?;
        let at = own_ptr(v)?;
        er.sets.iter().find(|x| x.0 == at).map(|x| x.1)
    }

    /// Whether a member made with this origin is of a struct made where it is read: one
    /// given a term of its own as its fields were read (`inst`), not a struct of the file
    /// (a field of one is its own), the struct being lowered, a member of what Rust gives,
    /// nor a member of a list walked (a parameter).
    fn anonymous(&self, o: &Origin) -> bool {
        let Origin::Field(mut t, _) = o else { return false };
        while let Term::Field(b, _) = &self.cx.terms[t as usize] {
            t = *b;
        }
        if !matches!(self.cx.terms[t as usize], Term::Sym(_)) {
            return false;
        }
        let Some(er) = &self.export_reads else { return false };
        er.made_insts.contains(&t) && !er.struct_values.iter().any(|sv| sv.inst.get() == Some(t))
    }

    /// Whether the term `t` reads an input: a value the host narrows to one value when it
    /// runs the program (book, "Inputs"; OPEN_QUESTIONS 95). A field nobody narrows is its
    /// set; the host narrows two kinds of them:
    ///
    /// - a list of events nobody narrows, which the event runtime gives every event sent to
    ///   it (`input_terms`, read where it is, by any statement);
    /// - while the program is lowered for Rust, what the struct being lowered reads that the
    ///   program leaves a set: its fields, and the names and struct fields of the file it
    ///   reads (every field nobody narrows then).
    ///
    /// Inside the question whether a struct has a value, or is in a struct set (`choosing`),
    /// every field nobody narrows is one member to choose. A `match` over a field nobody
    /// narrows makes the same tests either way (each arm takes its part of the set,
    /// OPEN_QUESTIONS 123); what differs is a name read as a pattern (`as_pattern`) and the
    /// messages (`not_one_value`).
    pub fn reads_input(&self, t: TermId) -> bool {
        if self.choosing > 0 || self.for_rust {
            return true;
        }
        let mut stack = vec![t];
        let mut seen = std::collections::HashSet::new();
        while let Some(x) = stack.pop() {
            if !seen.insert(x) {
                continue;
            }
            if self.input_terms.contains(&x) {
                return true;
            }
            stack.extend(self.cx.terms[x as usize].children());
        }
        false
    }

    /// Why a value worked out from what is not one value is not one value: it waits for an
    /// input (a value the host gives as the program runs), or it is worked out from a field
    /// nobody narrows, which is its set (OPEN_QUESTIONS 95).
    pub fn not_one_value(&self, v: &V) -> &'static str {
        let t = match v {
            V::Res(t, _) | V::Choice(t, ..) | V::Guarded(t, _) => Some(*t),
            _ => None,
        };
        if t.is_some_and(|t| self.reads_input(t)) {
            "this is a set of many values when compiling: it follows from a value that arrives while the program runs"
        } else {
            "this is a set of many values, not one value: it is worked out from a field nobody narrows, which is its whole set"
        }
    }

    /// A value read as a pattern (`old is was`): a field nobody narrows, read as one, is its
    /// set (OPEN_QUESTIONS 95). The evaluator keeps such a field as a symbol in its set, so
    /// that a field written from it is that same set (`b: a`); as a pattern it is the set.
    ///
    /// So is a value worked out from such fields alone (OPEN_QUESTIONS 127 (a)): `x is P` over
    /// a set is the set of its answers, and as a pattern that is the set of what it holds, so
    /// `true is (f"{p}{Str}" is Word)` asks whether some text that begins with `p` is a word.
    pub fn as_pattern(&mut self, s: V) -> V {
        match &s {
            V::Res(t, set) if self.from_sets_alone(*t) => {
                self.mode_tests += 1;
                if !self.reads_input(*t) {
                    return (**set).clone();
                }
            }
            // a choice made on such fields alone: either value
            V::Choice(c, a, b) if self.from_sets_alone(*c) => {
                self.mode_tests += 1;
                if !self.reads_input(*c) {
                    let (a, b) = ((**a).clone(), (**b).clone());
                    let (a, b) = (self.as_pattern(a), self.as_pattern(b));
                    return V::union(vec![a, b]);
                }
            }
            _ => {}
        }
        s
    }

    /// An expression read as a pattern (`true is (f"{p}{Str}" is Word)`), worked out from
    /// fields nobody narrows alone: the set of what it holds, as `as_pattern` says, also where
    /// each field nobody narrows is one member to choose (`choosing`): what `choosing`
    /// changes is a name read as a pattern, and `x is P` over a set is the set of its answers
    /// whichever way the program is read (OPEN_QUESTIONS 127 (a)). Lowered for Rust, such a
    /// field is an input given later, and the pattern a test as the program runs.
    pub fn as_pattern_expr(&mut self, s: V) -> V {
        // (decided alike in every way to read but Rust's: kept apart for Rust alone,
        // `rust_tests`)
        let before = self.mode_tests;
        let saved = self.choosing;
        if !self.for_rust {
            self.choosing = 0;
        }
        let r = self.as_pattern(s);
        self.choosing = saved;
        if self.mode_tests != before {
            self.mode_tests = before;
            self.rust_tests += 1;
        }
        r
    }

    /// Whether the term is worked out from fields nobody narrows alone (symbols that are no
    /// input, and constants): no parameter of a struct that combines with itself, no port.
    fn from_sets_alone(&self, t: TermId) -> bool {
        let mut stack = vec![t];
        let mut seen = std::collections::HashSet::new();
        let mut sym = false;
        while let Some(x) = stack.pop() {
            if !seen.insert(x) {
                continue;
            }
            match &self.cx.terms[x as usize] {
                Term::Sym(_) if !self.input_terms.contains(&x) => sym = true,
                Term::Sym(_) | Term::Param(..) | Term::Port(_) | Term::Call(..) | Term::Each(..) => return false,
                other => stack.extend(other.children()),
            }
        }
        sym
    }

    /// The name of the file whose value is a set of maps of the symbol `t`
    /// (`Prices[k for [k, v] in [[Str, Int32]; _]]: v`, a map whose term is a symbol of its own).
    /// Of several names of one such set (`prices: Prices: {}`), the one the exported struct
    /// being lowered reads.
    pub fn map_set_name(&self, t: TermId) -> Option<String> {
        let names: Vec<String> = self
            .defs
            .iter()
            .filter_map(|d| match &*d.state.borrow() {
                DefState::Done(v) if !d.lib && self.map_sets(v).contains(&t) => Some(d.name.to_string()),
                _ => None,
            })
            .collect();
        let read = self.export_reads.as_ref().map(|er| er.map_reads.clone()).unwrap_or_default();
        names.iter().find(|n| read.contains(n)).or(names.first()).cloned()
    }

    /// The symbols of the sets of maps in `v` (a map whose term is a symbol of its own, alone
    /// or among the members of a union: `Prices[k for [k, v] in [[Str, Int32]; _]]: v`).
    fn map_sets(&self, v: &V) -> Vec<TermId> {
        match v {
            V::Map(m) if matches!(self.cx.terms[m.term as usize], Term::Sym(_)) => vec![m.term],
            V::Union(xs) => xs.iter().flat_map(|x| self.map_sets(x)).collect(),
            _ => vec![],
        }
    }
}

/// A copy of a set of its own (a new place in memory, the same set), and that place.
fn own_copy(v: &V) -> Option<(V, usize)> {
    let c = match v {
        V::Union(xs) => V::Union(Rc::new((**xs).clone())),
        V::Inter(xs) => V::Inter(Rc::new((**xs).clone())),
        V::Cmp(c, x) => V::Cmp(c.clone(), Rc::new((**x).clone())),
        V::Ty(_) => V::Union(Rc::new(vec![v.clone()])),
        // each in its own form (a test that reads the form, as the door's of `3 | 5 | 8`,
        // still sees it)
        V::Num(n) => V::Num(Rc::new((**n).clone())),
        V::Listed(l) => V::Listed(Rc::new(super::val::ListedV { list: l.list.clone(), members: l.members.clone() })),
        V::ListSet(l) => V::ListSet(Rc::new(ListSetV { source: l.source.clone(), member: l.member.clone(), source_name: l.source_name.clone() })),
        V::Rec(fs) => V::Rec(Rc::new((**fs).clone())),
        // any other set: a union of it alone
        _ => V::Union(Rc::new(vec![v.clone()])),
    };
    let at = own_ptr(&c)?;
    Some((c, at))
}

/// The place in memory of a set `own_copy` makes.
fn own_ptr(v: &V) -> Option<usize> {
    Some(match v {
        V::Ty(d) => Rc::as_ptr(d) as *const u8 as usize,
        V::Union(xs) => Rc::as_ptr(xs) as *const u8 as usize,
        V::Inter(xs) => Rc::as_ptr(xs) as *const u8 as usize,
        V::Cmp(_, x) => Rc::as_ptr(x) as *const u8 as usize,
        V::Listed(l) => Rc::as_ptr(l) as *const u8 as usize,
        V::Num(n) => Rc::as_ptr(n) as *const u8 as usize,
        V::ListSet(l) => Rc::as_ptr(l) as *const u8 as usize,
        V::Rec(fs) => Rc::as_ptr(fs) as *const u8 as usize,
        _ => return None,
    })
}

/// A value known in kind (`Ev::given_known_in_kind`): a known scalar, a struct, a list whose
/// members are written out, or a text that arrives (nothing in it to combine on again; a
/// struct that combines with itself on a text it makes shorter is still too deep, as it was
/// not built before).
fn known_in_kind(v: &V) -> bool {
    match v {
        V::Val(_) | V::Held(_) => true,
        V::Struct(_) => true,
        V::List(l) => l.tail.is_none(),
        V::Res(_, set) => matches!(&**set, V::Ty(d) if matches!(**d, crate::value::Desc::Str)) || matches!(&**set, V::Regex(_)),
        _ => false,
    }
}

/// Whether a set is of plain values: numbers, texts, Bools, tags and keywords
/// (`Ev::build_from_itself`).
fn plain_desc(d: &Desc) -> bool {
    match d {
        Desc::Rational | Desc::F64 | Desc::F32 | Desc::Str | Desc::Tags | Desc::Keyword | Desc::Never | Desc::Range { .. } => true,
        Desc::Single(v) => !matches!(v, Value::Map(_)),
        Desc::Tag(_, payload) => payload.is_none(),
        Desc::Union(ds) => ds.iter().all(|d| plain_desc(d)),
        _ => false,
    }
}

/// The value a `match` arm around `env` narrows the field `f` of `b` to (`Frame::Narrowed`):
/// the same field of the same value, a struct or a value given later (the same term).
pub(crate) fn narrowed_field(env: &Env, b: &V, f: &str) -> Option<V> {
    let same = |o: &V| match (o, b) {
        (V::Struct(x), V::Struct(y)) => Rc::ptr_eq(x, y),
        (V::Res(x, _), V::Res(y, _)) => x == y,
        _ => false,
    };
    let mut cur = Some(env);
    while let Some(e) = cur {
        if !e.narrowed_fields {
            return None;
        }
        if let Frame::Narrowed(n) = &e.frame {
            if let (Some(o), true) = (&n.of, n.name == f) {
                if same(o) {
                    return Some(n.value.clone());
                }
            }
        }
        cur = e.parent.as_ref();
    }
    None
}
