# Types as data, and programs as data

Decided by the designer on 2026-11-28 (all recommendations accepted). This is the working
design for agents; the illustrated version is the "Programs as Data" page
(claude.ai artifact GzZcXXNKv94KEEiFcKe2gq). OPEN_QUESTIONS 93 and 124 hold the decisions'
history. ROADMAP.md orders the work.

**Status (branch `types-2`, 2026-11-28).** Built: `Checked` with `Sound` and `module_rule`
gone (§4, §5); `Union: { id, any_of, has, either }` and its rule for the other fields (§2);
OPEN_QUESTIONS 125 as decided (A (b), B (a), C (a), D (a), E (b)): a struct that writes `has`
stands for a set, and such a type's own `both` and `either` decide `:` and `|` between two of
its sets (§2, `setkinds.rs`); the laws (`MeetSemilattice`, `JoinSemilattice`, `SetAlgebra`)
tried on samples; `Span`, `Excluded`, `Within` and `Congruent` in the prelude, with
`numset.rs` as the tested fast form (§3). Not built: the sized sets (`Int32` …) restated with
`Within` (TODO.md: an evaluator bug it shows); `Range` in the prelude (§4's comparison over
sets).

### Choices taken while building 125 (no question needed; recorded here)

- **Asked only between two sets.** A type's own `both`/`either` is asked when *both* sides
  stand for a set (write `has`). `Within: { lo: 0, hi: 9 }` is the braces that give `Within`
  its ends, which are no set: met field by field. (This is what A (b) gives for these braces
  anyway, since the arms know only two spans, and it keeps the type's own definition, `Within:
  Span: Checked: { … }`, from asking the braces' `both` of itself.) As Prolog's
  `attr_unify_hook`, called only when both sides carry the attribute.
- **A type met with a set made from it is that set**: `Congruent: c` with `c` made from
  `Congruent` (narrowed or copied) is `c`, before any `both` is asked (idempotence; it also
  keeps a type's arms from working on its own unnarrowed fields).
- **No direction check between two sets.** `:` of two sets that stand for a set is a meet of
  sets; the check that the right side only narrows the left (question 49) is about data.
- **Membership.** A value that is not a struct is in such a set by its `has`; a struct is in it
  as any struct is in a struct, and where it is not (and does not itself stand for a set), by
  its `has` (a `Union` written by hand holds its alternatives' values). `x: S` for `x` not a
  struct is `x` where `has` holds, empty where it does not, a run-time test where it depends.
- **`Ev is Union` is `false`.** `is` asks of a value of its left side; a value of `Ev` is one of
  its alternatives. D (a) holds otherwise: `Ev.id == Union.id`, the kinds are `[a.id for a in
  Ev.any_of]`, and a `Union` written by hand is one.
- **The gap answer is a `Union` written by hand** (`Union: { any_of: [a, b] }`, as this design
  wrote for `Span`), not `never`: a field or list member holding `a | b` is a value of it, so
  the laws could not ask a `V::Union` about its members; `Union` writes `has` and an `either`
  that adds one more alternative.
- **Ends of a `Within`**: a number (in the set), `Excluded: { at }` (not in it, Rust's
  `Bound::Excluded`) or `None` (no end). A `Within` is `Checked` to hold a number, so `{ ..a,
  lo, hi }` of two that share nothing is empty (C (a)).
- **`Congruent` counts remainders from below** (`x - m * (x / m).floor == r`, so `-3` is in
  `{ m: 4, r: 1 }`), the class the Chinese remainder theorem works on; `%` is Rust's, signed
  as the left side. Euclid's steps are written over numbers (`euclid`, `euclid_s`).
- **The fast form**: a `Within` or `Congruent` whose fields are known, met with a set of
  numbers (or a value), is kept in `numset.rs`'s form; one is recognised by the prelude
  definition's literals among its own pieces, with no other piece writing `has`. Two of them
  met where no `both` answers are met in that form too. `library_tests.rs` (`number_sets`)
  checks the prelude's `both`/`either` against `NumSet::meet`/`join` on spans and classes.
- **Laws** are asked of the sets the operators make, each tested on the structure's `points`
  (`x is m` for `m` the made set). `MeetSemilattice` samples must meet in sets that hold
  something; `spans_apart` (a `JoinSemilattice`) tries the gaps.
- **Evaluator fixes on the way**: `and`/`or`/`not` of a set of Bools (`true | false`) is the
  set of the answers (was `never`); a `match` standing for `_` (`declare`) gives `_` through
  `and`/`or`/`not`.

## 1. The core idea: a type and a value are both sets

Everything boils down to sets. `{ x: Int32 }` is a type; narrowed to `{ x: 3 }` it is
data. A field nobody narrows is its set (question 95), so a type is read exactly as a value
is:

```graph
Between: { lo: Int32, hi: Int32 };
Between.lo                    // Int32
[k for [k, _] in Between]       // ["hi", "lo"]
b: Between: { lo: 2 };        // lo is 2, hi is still Int32
```

There is no "not known yet" value: a value not narrowed to one member is the set it is in,
and the evaluator keeps all it knows about that set (`f"{points} points"` is the texts
ending in " points", never all of `Str`). There is **no separate description of types**: no
`.type` field, no `shape` struct, no `reify`/`reflect`. What could not be read so far (a
union's alternatives, a condition's contents, how number sets combine) becomes fields
written in the prelude.

## 2. `|` and `:` are operators: `either` and `both`

As `a + b` reads `add`, `a | b` reads `either` and `a: b` reads `both` (the lattice's join
and meet; the book uses the plain words, which are also the evaluator's names `Either` and
`Both`). The prelude's operator table maps `:` to `both` and `|` to `either` as it maps `+`
to `add`.

| | `both` (`:`) | `either` (`\|`) |
|---|---|---|
| for sets | the largest set inside both | the smallest set holding both, exactly |
| when a type writes none | field by field: each field agrees with the same field of the other (today's meaning of `:`) | `Union: { id, any_of: [a, b] }` |
| may be empty | yes (`never`) | no |

**Question 124 I, decided (a):** the core's meaning of `:` is field-by-field agreement; a
`both` a type writes decides instead, as `+` reads `add`. (The prelude cannot give every
value a default `both` that a type replaces, since two copies of a field must agree.)

### `Union`

*Built (types-1, types-2): the prelude's `Union` with `has`, `either` and the rule for its
other fields; `Ev.any_of`; `Ev.id` is `Union`'s.*

```graph
Union: { id, any_of: [_; _], has: { x: _, value: true is in [x is a for a in any_of] },
    either: …,
    self[k: Str: != "id": != "any_of": != "has": != "either"]: (either_all: { sets: [a[k] for a in any_of] }).value,
};                                  // prelude/sets.graph (the form of OPEN_QUESTIONS 145, 149)
Ev: OnClick | OnKey;                // is Union: { any_of: [OnClick, OnKey] }
Ev.any_of                           // [OnClick, OnKey]
[a.id for a in Ev.any_of]           // the kinds
Ev.target                           // every alternative's target, as today
```

- The prelude states of `Union` that each field other than `id`, `any_of`, `has` and
  `either` is the `either` of that field over the alternatives (the rule above), so reading a
  union through its members keeps its meaning. A union made with `|` is kept as its
  alternatives (`V::Union`), its `id` and `has` read from `Union` given them, its other fields
  through the alternatives, which is what the rule says (`s03_either_and_both` checks the two
  on a `Union` written by hand).
- `any_of`, not `one_of`: `|` lets a value be in both alternatives (`match` gives it to the
  first, question 123); it matches JSON Schema's `anyOf`/`allOf`; `one_of` stays free for an
  "exactly one" union later. The name `any_of` is taken on a union, as `build` is on every
  struct.
- The list holds the sets themselves: a value nobody narrowed is its set, so walking
  `Ev.any_of` gives the alternatives and `x is a` tests one.

### A type's own `both` and `either`

*Built (types-2): OPEN_QUESTIONS 125 as decided; the choices above.* Only a type that writes
`has` is met and joined by its own operators (E (b)); its arms say which pairs they know, and
`never` hands the pair to the other side's operator and last to the core (A (b)); it is asked
of any two sets and its arms decide (B (a)); the answer is a copy of the left side (C (a)).
Plain `Span` is data.

```graph
Span:   { lo: _, hi: _ };                                    // plain data
Within: Span: Checked: {
    lo: Rational | Excluded | None, hi: Rational | Excluded | None,
    has:      { x: Rational, value: … },                     // each end lets x in
    valid_if: not (ends_apart: { below: hi, above: lo, two_spans: false }).value,
    both:     { left: _, right: _, value: match [left, right] {
        [a: Within, b: Within] => { ..a, lo: (end_further: { … up: true,  tighter: true }).value,
                                         hi: (end_further: { … up: false, tighter: true }).value },
        _ => never,
    } },
    either:   { … overlapping or touching: one span; a gap: Union: { any_of: [a, b] } },
};
w: Within: { lo: 0, hi: 10 };
w: Within: { lo: 5, hi: 20 };       // both → { lo: 5, hi: 10 }
w: Within: { lo: 15, hi: 20 };      // both → { lo: 15, hi: 10 }: not Checked, empty
```

**Laws** (built). Pieces combine in any order and may repeat, so a type's `both` and `either`
must be idempotent, commutative, associative and exact. The prelude's `MeetSemilattice`
(`both_*`), `JoinSemilattice` (`either_*`) and `SetAlgebra` (both) name them; `holds` tries
them on `samples`, each made set asked about `points`. `spans`, `spans_apart` and `classes`
hold; a program that writes `lawful: true: (holds: { structure: … }).value` does not build when its
type breaks one, as for the other families.

Other languages: CUE (types and values in one lattice, `&` is the meet, no user-defined
meet); Prolog's attributed variables (`attr_unify_hook`) and CLP(FD) (a library decides how
its values unify); CRDTs/Bloom^L merge by a join ordered by information (their "join" is
our `both`).

## 3. Sets of numbers in the prelude

**Question 124 H, decided (a):** a struct that writes `has` stands for the set of values it
holds (opt-in; said in the book as its own reading).

*Built (types-2); the sized sets written with `Within` on `sets-fix`.*

```graph
Excluded:  { id, at: Rational };
Within:    Span: Checked: { lo: Rational | Excluded | None, hi: …, has: …, both: …, either: … };
Congruent: Checked: { m: Nat, r: Nat, valid_if: r < m,
                      has: { x: Rational, value: x - m * (x / m).floor == r },
                      both: /* the Chinese remainder theorem (`congruent_both`), or never */,
                      either: /* the class that holds the other, else a Union */ };
a: Int: Within: { lo: 0, hi: 255 };     // UInt8, in numset's form
Int32: Int: Within: { lo: -2147483648, hi: 2147483647 };   // and Int8 … UInt64 alike
```

`numset.rs` (intervals, remainders) stays as a tested fast path: the evaluator may use it
where it does exactly what the prelude's definition says, with tests that the two agree
(CLAUDE.md). `Congruent: { m: Nat, r: Nat }` keeps `Nat`: it describes sets while compiling
and never reaches generated Rust as data.

## 4. Conditions are operator structs; `Checked`

*Built: `Checked` and its error (`` `t` is not `Checked`: its `valid_if`, `lo <= hi`, is `9 <=
2`, which is false, … ``). Not built: a condition over sets kept as the comparison struct
(`Range.valid_if`).*

An operator is a field from the prelude's families, so `lo <= hi` is the prelude's
comparison given its two sides: over values in sets it stays that struct (the residual);
refined to one value, it is `true` or `false`.

```graph
Checked: { valid_if: true };                         // prelude: nothing else
Range:   Span: Checked: { valid_if: lo <= hi };
Range.valid_if                // the comparison over lo and hi's sets: its sides are readable
Range: { lo: 9, hi: 2 }       // empty; the error says `lo <= hi` does not hold
Box:     Checked: { w: Int32, h: Int32, valid_if: w > 0 and h > 0 };
Box:     Checked: { w: Int32, h: Int32, wide: w > 0, tall: h > 0, valid_if: wide and tall };
```

- Two `Checked` pieces meeting have two copies of `valid_if`, which must agree, so both must
  be `true`: a checked type built on another keeps both checks. Nobody writes that by hand.
- No `Checks` list: conditions that must be read one by one are named fields.
- `lo <= hi: true` inside braces stays as the short form nobody reads.
- Checking is unchanged: one value → worked out, `false` empties the struct; values from
  outside → the condition stays and generated Rust tests it at the door (`Range::new`
  refuses `lo > hi`; plain `Span` is a plain struct); comparing two sets → the exact
  procedures for the shapes the compiler knows (spans, remainders, text lengths), else
  "cannot tell" and checked on values.
- Narrowing never reads the form: `> 0` and `>= 1` are one set.

## 5. `Sound` goes; a rule is a struct's statement

*Built (branch `types-1`).*

`Sound[k: r"type"]: true` made any field spelt `type` be `true`, a rule over a
spelling found by the evaluator by its name (`module_rule`). `Checked` says it
explicitly, so `Sound` and `module_rule` go; each `type: c` becomes `Checked: { valid_if: c
}` or `c: true`. There is no single module rule: a rule is a statement a struct makes about
the structs it holds, at any depth, and `graphlang.graph` (prelude, `main.graph`, postlude)
is a struct like any other, so its statements about what it holds are how the prelude gives
every value the fields it should have (question 111).

## 6. The program's text as data

What was written and where is the one part of a value separate from its type (`5 + 5` and `10`
are one value, two texts).

**Status (branch `syntax-data`, 2026-11-28).** Built: the forms in the prelude (one per kind
of node of the Rust parser's tree, `SyntaxFile` … `SyntaxDiagnostic`), places relative to the
statement's `at` (decided D) with `pos_from`/`place_from` for the place in the file, the
converter from the Rust tree (`graph_syntax::book::data`: `text_data`, `file_data`,
`Data::text`, and back, `program_of`/`file_program`), the agreement test on every `.graph`
file of the repository and every book block (`crates/graph-syntax/tests/data.rs`: 300 programs,
75,000 facts, kinds, places, names and texts back the same; the 6 texts the parser refuses are
files with its error), the forms checked against the converter's table both ways
(`syntax_forms_agree_with_the_converter`), and `SyntaxFile`'s `program`
(`(program_of: { path, statements }).value`, `programs.rs`), which gives what including the
file gives (`tests/sections/syntax_data.rs`: small files and the tour). The book's page "The
program's text as data". Not built: `include` as reading, parsing and taking `.program` (below);
`.program` of a file with `include` or `extern` items, or of statements that arrive while the
program runs.

### Choices taken while building `syntax-data` (no question needed; recorded here)

- **The forms are top-level names spelt `Syntax…`** (`SyntaxOp`, `SyntaxExpr`), not fields of
  one struct `syntax`. Two evaluator gaps make the struct form wrong today, each tried: a union
  of structs written as fields of one struct (`m: { A: { id, … }, B: { id, … }, U: A | B }`)
  is read as one struct of their fields joined (`m.U.any_of` is no field; `m.U: a` keeps both
  alternatives), and so is a field that only names a top-level union (`m: { F: U }`); and a
  bare `id` in a field's braces is the id of each value made from it (an entity's), not of the
  kind. Top-level definitions are what the evaluator works out as sets that mention themselves
  (as `List`). When a field holding a union is read as that union, `syntax: { Op: SyntaxOp, …
  }` can gather them (TODO.md, "Programs as data").
- **One form per kind of node, grouped as the operator tables group them:** `SyntaxOp` is
  every `operators.binary` entry but `is` and the ranges (`op` its text, `op_place` where it
  is); `SyntaxPrefixed` every `operators.prefix` entry (`not`, `-`, the bounds, `in`; the
  operator starts the node, so its place is not kept); `SyntaxField`, `SyntaxIndex`,
  `SyntaxSlice` the postfix reads; `SyntaxRange`, `SyntaxPatternTest` (`x is P`). The others
  follow the tree: `SyntaxNumeral` (digits and suffix as written), `SyntaxQuoted` (the text it
  holds), `SyntaxRegex`, `SyntaxTruth`, `SyntaxOuter`, `SyntaxAnything` (`_`), `SyntaxNothing`
  (`never`), `SyntaxIdentity` (`id`, with the parser's `shown` and `field`), `SyntaxFieldName`,
  `SyntaxSection`/`SyntaxSubject`, `SyntaxList` (brackets: members and `SyntaxSpread`s, the
  tree's `List` or `Concat` by where the spreads are), `SyntaxRepeated`, `SyntaxBraces`
  (statements and `SyntaxCopy`s), `SyntaxWalk` (`for`, with `braces`), `SyntaxClause`,
  `SyntaxMatch`/`SyntaxArm`. `SyntaxUnparsed` is the node a parser that goes on after an error
  keeps (the Rust parser stops at its first, so it never makes one); not `Error`, which is the
  diagnostic's severity. Names complete "x is …" (`Prefixed`, `Repeated`, `Walk`,
  `Inclusion`, not `Prefix`, `Repeat`, `For`, `Include`).
- **Patterns share the expressions' forms:** `SyntaxPattern` is `SyntaxNarrowed` (`p: set`),
  `SyntaxListPattern`, `SyntaxStructPattern` (`SyntaxFieldPattern`s), or an expression: a
  `SyntaxName` in a pattern names the value, `SyntaxAnything` fits anything, any other
  expression is a test. A statement's `left` is a pattern or (any other expression) a
  condition, as the parser's `left_of` reads it.
- **What a file holds:** `statements` are `SyntaxItem`s (`SyntaxStatement`, `SyntaxInclusion`,
  `SyntaxExternType`, `SyntaxExternRustFn`; the tree's `Scope` is made by the compiler, never
  written, so it has no form); a file also keeps its `doc` and its `// silence:` comments
  (`SyntaxSilence`). `SyntaxDiagnostic` mirrors the parser's error (`code`, `message`, `place`,
  `because`, `help`, `fixes`), its `severity` `SyntaxError` or `SyntaxWarning` by the code;
  `SyntaxFix` mirrors its fix (`place`, `text`, `insert`, `remove_comma`). Diagnostics and
  silences have places in the file.
- **Positions:** line and column from 1, the column in chars, as the compiler's messages say
  them (LSP's are from 0; its host subtracts). Counted from an `at`, `line` is how many lines
  after it, and on its line `col` how many chars after it; on a later line `col` is the column.
  Every statement has an `at`: one in braces counted from the statement around it, so an edit
  inside one field leaves its siblings equal values. `SyntaxSpread` has no place (the tree has
  none). `pos_from` and `place_from` are structs of the library, not fields of a position: a
  field that takes givens makes a position no longer plain data to show.
- **The converter writes the data in the language** (`Data::text`: each node its form narrowed
  with its fields, places and positions as plain braces, which the form's field narrows), so a
  program holds a file's data as any value; `program_of` reads it back, each node at a span at
  the place the data says (a text of its own with a one-char token at each place: the evaluator
  tells ids and errors apart by their places).
- **`program`** is `(program_of: { path, statements }).value`, the one provided piece
  (`library.rs`'s table): the statements read back as the tree and worked out as one struct in
  a scope of their own that sees the library, as `include … as` makes one; kept by the
  statements (two files with the same statements are one program). Statements that are a set
  mean a set of programs, `_`.
- **`include` is not yet a file's `program`:** that needs reading a file while compiling as a
  value of the language (today only `include` itself reads, with the host's `Files` policy),
  and `parse` written in the language (`parse.graph`, §7); `.program` of a file that itself
  includes or names Rust items is not built either. `include` is unchanged.

```graph
// graphlang.graph, "the program's text" (as built: the forms are top-level, spelt `Syntax…`)
SyntaxPos:        { line: UInt32, col: UInt32 };   // u32 in Rust; col in chars
SyntaxPlace:      Span: { lo: SyntaxPos, hi: SyntaxPos };
SyntaxStatement:  { id, at: SyntaxPos, left: SyntaxPattern, right: SyntaxExpr, doc: Str | None,
                    place: SyntaxPlace };        // places relative to `at`
SyntaxExpr:       SyntaxName | SyntaxNumeral | SyntaxQuoted | … | SyntaxOp | SyntaxPrefixed
                  | SyntaxList | SyntaxBraces | SyntaxWalk | SyntaxMatch | SyntaxUnparsed;
SyntaxOp:         { id, op: Str, left: SyntaxExpr, right: SyntaxExpr, op_place: SyntaxPlace,
                    place: SyntaxPlace };
SyntaxFile:       { id, path: Str, doc: Str | None, statements: [SyntaxItem; _],
                    silences: [SyntaxSilence; _], errors: [SyntaxDiagnostic; _],
                    program: (program_of: { path, statements }).value };   // the one provided piece
SyntaxDiagnostic: { id, code: Str, message: Str, place: SyntaxPlace, severity: SyntaxError | SyntaxWarning,
                    because: [Str; _], help: Str | None, fixes: [SyntaxFix; _] };
```

- `file.program` is the program a text means, worked out and kept by the kept program, so
  the salsa behaviour comes with it. `include "f.graph" as m` is reading the file, parsing
  it and taking `.program`. A program that does this on text arriving while it runs links
  the evaluator (pay for what you use).
- **Sized sets throughout:** the compiler's own data uses sets with a Rust form (`UInt32`
  positions, `UInt8` precedences), never `Nat`, so the parser compiled to Rust holds `u32`
  and `u8`. A file past 4 billion lines or chars is refused at the door.
- **Decided D (b):** places are relative to their statement's `at` (rust-analyzer's `AstId`
  idea), with a library field for the absolute place in messages, so after an edit the
  other statements are equal values (twins).
- The node under the cursor: the one whose place, taken as a `Range`, meets the cursor's
  with `both` without being empty.

## 7. The lexer and parser, written in graphlang (`parse.graph`)

Each pass is a field over the one before; an edit works out again only what it touched.

**Status (branch `parse-graph`, 2026-11-30).** Built: `parse.graph`, in the library
(`crates/graph-compiler/src/book/parse.graph`, after `events.graph`): `(parse: { text, path
}).statements`, `.errors` and `.doc` are the values of the syntax forms the Rust parser's tree
converts to (§6), statement for statement and node for node, places counted from each
statement's `at`. It reads statements, every operator by its rank, prefix operators and
bounds, sections, `x is P`, ranges (`..=` as the parser writes it, `b + 1`), postfix reads,
lists (spreads, `[x; n]`, walks), braces (fields, puns, copies, `{ k: v for … }`), `match`,
texts with holes (`f"…"`, read into what it is short for), `include` and `extern`,
`///` and `//!` lines. Question 127 (a) is what the lexer stops by; `Begins` is gone from
`lex.graph`. Agreement: `tests/sections/parse_graph.rs` (fast tier: small programs and the
tour; slow tier: every program the converter's test reads, with the count printed). Coverage
and speed: IMPLEMENTATION_LOG, "parse.graph" and "The parser's speed and memory" (branch
`parser-speed`: texts with holes with escapes in a hole's code and named widths, `w$`, and
raw texts with two `#`s; the evaluator lets go of what nothing reads again while it works,
`collect.rs`, and a copy or a narrowing keeps the fields it does not change; branch
`parser-speed-2`: the whole prelude and `parse.graph` itself are read, the fixpoint, and every
file of the repository alike, `slow::parse_graph_coverage`). Not built: TODO.md, "parse.graph:
what is left".

### Choices taken while building `parse.graph` (no question needed; recorded here)

- **In the library, not a file a program includes.** §8 already calls `parse` as a library
  name. A file of the program is checked definition by definition with each field nobody
  narrows read as its set (a definition is worked out for every value it could be given): a
  recursive descent then lexes a set of texts (not built) and narrows sets of the recursive
  forms by each other (each check of `SyntaxExpr`'s 25 alternatives starts the others again).
  The library's definitions are checked where they are used, as `split_from` and `numeral`
  are. Every name it adds is spelt `parse_…` (`Lexeme…`, `ParseNode`, `ParseContext`,
  `Parsed`, `ParseFailure`, `ParseToken` for the kinds), as the prelude's own steps are, so
  that no program's pattern reads one by chance (the frozen-names test lists them).
- **The kinds of token are `LexemeSpace`, `LexemeComment`, `LexemeWord`, `LexemeNumber`,
  `LexemeQuoted`, `LexemeRaw` (`r"…"` with up to three `#`s) and `LexemeSymbol`**, `Lexeme` their union in
  that order (`Number` is the prelude's numbers). `parse_longest_in: { cs, set: == k, … }`
  passes each kind as itself (question 1 (a)) and stops where `true is (f"{p}{Str}" is set)`
  is `false` (question 127 (a)).
- **Statements are cut while lexing** (`parse_tokens`, one tail loop): a `;` at bracket
  depth 0 ends a statement, and texts and comments are tokens, so a `;` inside one never
  counts: §7.1's fold over chars and §7.2's lexer in one pass. Each statement's tokens are
  then read on their own, so one that cannot be read does not spoil the others.
- **A token is `ParseToken: { text, lo, hi, doc }`**: its place in the file and the `///`
  lines written just before it (a doc before a closing bracket is never read, as the Rust
  parser drops it). `////` is a plain comment, as in Rust; `//!` lines are the file's.
- **What a piece of the descent gives:** `Parsed: { id, node, rest }` or `ParseFailure: {
  id, message, lo, hi }`. Both have an `id`: structs are open, so a value without `message`
  could still be narrowed to have one, and a `match` tells the two apart by their ids. A
  node is said to be a `ParseNode: { id: _, place: SyntaxPlace }`, not `SyntaxPattern |
  SyntaxItem`: what the descent makes is a form either way, and the narrower set made each
  `Parsed` check its node against every alternative.
- **Places are the file's during the descent, and counted from statements after it**
  (`parse_relative`, pass 3): a struct pattern (`{ x: p }` in an arm) and `{ k: v for … }` turn
  statements into a pattern or a list member whose places count from the statement around,
  which one pass after the descent does once.
- **A symbol's place is its first char** (`op_place` of `==` is the first `=`), as the Rust
  parser's tokens are one char each; a word's (`and`) is the word.
- **A list pattern's tokens are matched as `ParseToken: { text: "(" }`**, a set, not the
  struct pattern `{ text: "(" }`: in an arm a struct pattern names its fields (`text`), and two
  of them in one list pattern would ask for the same `text` twice.
- **Recovery:** a statement that cannot be read is left out and its error (`E-SYNTAX`, the
  Rust parser's message where it says the same, the place in the file) is in `errors`;
  the next statement is read from its own first token.
- **Texts with holes** are read in the language as the Rust parser reads them: the pieces of
  the text, `{{`/`}}` kept, each hole's code lexed and read where it is written, `{x:?}` a
  `{:?}` in the text; a hole that is the name `text` or `with` is written `^text`.

1. **Statements:** split at each `;` outside braces, brackets, texts and comments
   (`text.statements`, a fold over chars). Each statement is lexed and parsed from its own
   start.
2. **Lexer: the rules are a union.**
   ```graph
   Space: r"\s+";  Comment: r"//[^\n]*";  Word: r"[A-Za-z_][A-Za-z0-9_]*";
   Number: r"[0-9][0-9_]*(\.[0-9][0-9_]*)?";  Quoted: r#""(\\.|[^"\\])*""#;
   Symbol: in operators.symbols;
   Lexeme: Space | Comment | Word | Number | Quoted | Symbol;   // Union: { any_of }, in order
   Token:  { text: Str, place: Place };                          // no kind field: the kind is the set its text is in
   ```
   `Lex: { rest, at, candidates: [(rest.prefixes.longest_in: { set: k }).value for k in
   Lexeme.any_of], found: candidates.longest, next: (at.past: { text: found }).value, tokens:
   … }`: the longest match wins, the earlier alternative on a tie; an unknown char becomes
   `E-PARSE` in the parser. The lexer, highlighter and tree-sitter printer all read
   `Lexeme.any_of`. For speed the evaluator steps each regex's automaton a char at a time
   (cheaper work, not a native answer).
3. **Parser: recursive descent with list patterns, nodes are types.** `Parsed: { node:
   syntax.Expr, rest: [Token; _] }`; `operand` matches `[n: { text: Number }, ..rest]`,
   `[w: { text: Word }, ..rest]`, `[{ text: "(" }, ..rest]`, …; `expr` and `climb`/
   `climb_one` climb by precedence read from `operators.binary[op].rank` (`min: UInt8`). An
   `Error` node takes one token; a statement's parse ends at its own end, so one bad
   statement does not spoil the file. `syntax.Expr.any_of` lists the node kinds.
4. **Later passes give checked kinds of plain syntax**, as `Range` is a checked `Span`:
   ```graph
   Resolved: syntax.File: Checked: { uses: [syntax.Use; _],
       undefined: [u for u: { def: None } in uses], valid_if: undefined == [] };
   ```
   Names and scopes (`defs`, `uses`, the book's "Where a name is looked for"); to the core
   (`|` → `either`, `:` → `both`, conditions → operator structs, literals → makers); checks →
   `[Diagnostic; _]` per definition from `.program`; optimizer passes (DESIGN_OPTIMIZER).
5. **Written as steps of `parse.graph`** (structs of the library, `parse_…`): the statements
   (`parse_tokens`), `parse_longest_in`, `parse_past`, the postfix reads, braces, brackets,
   `match` arms, `parse_unquoted`. **Not written as fields of texts yet:** `prefixes`,
   `longest`, `without_prefix`, `closed_by`, `numeral` (each is a step of the parser, not a
   field a text has).
6. **The operator tables (built 2026-11-28, branch `op-tables`).** `operators` in
   `graphlang.graph`; the Rust parser climbs by its own copy (`graph_syntax::book::operators`)
   and a compiler test (`operators_agree_with_the_parser`) checks the two entry for entry,
   both ways. As this section assumed: `operators.binary[op].rank` (a `UInt8`) and
   `operators.symbols`. Chosen while building:
   - An entry is an `operators.Fixity: { field: Str | None, rank: UInt8, associativity }`,
     Haskell's word for an operator's rank and grouping. `field` is what the operator reads
     (`+` → `add`, `<` → `cmp`, `:` → `both`, `|` → `either`, `-x` → `neg`, `or` → `or`, the
     table that gives a default in place of a `Failure`); `None` where it reads no field of
     the values it is given (`and`, `not`, `is`, `in`, `..`, `.`, `[`), so nothing claims a
     field that is not there.
   - `associativity` is one of three tags, `LeftAssociative`, `RightAssociative`,
     `NonAssociative` (adjectives: "`+` is left-associative"; tags become a Rust enum). A
     prefix operator is right-associative when it may stand before another of its rank (`not
     not a`: its operand is read at its own rank) and non-associative when not (a bound's
     operand is read one rank tighter, a range: `in 0..=9`).
   - The bounds (`> 0`, `in xs`) are prefix entries at the comparisons' rank; a range with no
     end (`1..`) is a postfix entry, as are `.` and `[`.
   - `surround` is keyed by the opening bracket, each entry `{ close }`.
   - `symbols` lists every symbol read as one token, the longest where characters could be
     read as several, including the ones the language has no place for (`&`, `&&`, `||`,
     `->`, `+=`, …, `<<`, `>>`, `::`): they must be read whole for the parser to refuse them
     with what to write instead, and so that `+=` is never `+` then `=`. `..=` is one
     symbol, as in Rust.
   - Ranks are 1 (`:`) to 12 (`.`, `[`), with no gaps; `x is P` reads a pattern on its right
     (a bound, `in xs` or a value one rank tighter), which the parser builds itself, as it
     builds a field read after `.`.

**Bootstrapping:** the Rust parser parses `parse.graph`; `parse.graph` parses the prelude,
every book program and example, compared node for node with the Rust tree (places, error
codes and messages); fixpoint: `parse.graph` parsing itself matches; then the compiler reads
through `parse.graph`. **Decided G:** keep the hand-written Rust parser as stage 0 and the
agreement check until `parse.graph` has been stable a while, then check in the parser
`graph-codegen` generates from `parse.graph` and delete the hand-written one.

**Decided E (a):** extend the 2026-11-28 primitives exception to texts: the evaluator may
hold `Str` as Rust `String` (shared) and a one-char text as `char`, slices as views, with
agreement tests against the written `split`/`join`/`starts_with`. The book says `chars`
gives Unicode scalar values, as Rust does. Tail steps (`lex` → `lex` → …) run as loops, not
Rust stack frames. Built on branch `text-speed` (`texts.rs`, `tail_chain`; IMPLEMENTATION_LOG,
"Texts as views"). Found building it: §7.2's walk over a kind's prefixes needs to ask that no
text beginning with the prefix is in the kind, and `longest_in: { set: k }` passes a set only
under question 1's answer (OPEN_QUESTIONS 127).

**Decided (2026-11-30, coordinator, on the designer's "take every recommended path"; CLAUDE.md
"everything boils down to sets"): a template built only from sets needs no term.** A text with
holes whose every hole is a known value or a set held as a set (`f"{p}{Str}"` with `p` one text,
`f"{Str} points"`) is the set of texts it writes, a regex set (`f"{p}{Str}"` is the texts that
begin with `p`): nothing in it arrives while the program runs, so nothing is left for Rust to
work out and no term is made. A term is made only where a part's value arrives while the
program runs (a field nobody narrows, an input: a symbol in its set), and then the template is
that value's `format!` as before, in the same set of texts. So the lexer's question `true is
(f"{p}{Str}" is k)` is a question about two sets, answered with automata (some text beginning
with `p` is in `k` or none is), and makes nothing that lives for the rest of the run (it made a
symbol, a template and a test term for each prefix of each token, kept for the whole run). A
hole written other than plainly (`{:?}`, `{:x}`, `{:e}`) of such a set keeps the run-time way,
whose checks say what those write. Built on branch `parser-speed-2`: `format_of_sets`
(`residual.rs`); a struct the library works out a field of keeps the sets it is given as they
are, and so the set it gives (`field_end`); `format` does not need a set to try for one text;
a `match` and `x is P` on a set of texts with no term let it flow through the arms as it is,
decided with automata (`eval_match`, `fits_regex`). Lexing 10,000 chars made 43,074 terms and
makes 3,700 (IMPLEMENTATION_LOG, "The parser's speed and memory, round 2").

**Choices taken while building `eval-cost-3` (no question needed; recorded here; IMPLEMENTATION_LOG,
"The evaluator's cost a struct, round 3"):**

- **A spread is the walk it is short for, given its parts once.** `[a, ..xs, b]` means `[m for
  part in [[a], xs, [b]] for m in part]` (section 4); the evaluator works each part out once
  (it must, to see whether one is a set of lists or arrives while the program runs) and then
  works that walk out with its list of parts read from those values, not from the parts'
  expressions again. Nothing else changes: the walk is still what the list is.
- **The statements of braces are shared** (`graph_syntax::book::Entry::Statement` holds an
  `Rc<Statement>`): the evaluator keeps a literal's statements as written where their left is
  one name; a copy held every braces written inside it, and was copied again at each level.
- **Whether two definitions share a member is asked once.** Two struct sets made only of
  definitions that do not depend on the place they are written (`definition_key`) give the
  same answer wherever they are compared; it is kept by their pieces and the way to read, but
  not where the answer met a question being answered inside it (that answer only claims
  nothing).
- **A definition met with braces at once is met as it is** (`D: { … }` with `D` a name): the
  meet is a new value of `D`, so `D`'s value is not first copied as a new value of its own;
  where the braces add nothing, the meet is copied then. Not for a definition made by a `:`
  (a copy does not keep its `:`s) nor one that stands for a value not known.
- **A long list has no key** (tried: by where it is kept). Keyed so, a context holding the
  library's index would have one, and `html.graph`'s names took 18.8 million steps rather than
  23; but each step of the parser handed a long list on was then kept in the twins table, and
  the whole prelude's parse held 360 MB more. Taken out. (Tried again on `eval-gaps-2`, keyed
  only once met again: 15.9 → 13.4 million steps, and 286 MB more held parsing the prelude.
  Taken out again.)

**Choices taken while building `eval-gaps-2` (no question needed unless named; recorded here;
IMPLEMENTATION_LOG, "Evaluator gaps, round 2"):**

- **The three `E-UNSUPPORTED`s the tree-sitter printer met were fields that need themselves.**
  In `(join: { parts: [c for c in text.chars], by: "" })`, `text` is `join`'s own `text` (the
  braces on the right of `join:` have `join`'s fields), which is worked out from `parts`; in
  `(join: { parts: (split: { text, by: this }).parts, by })`, `{ text }` is `^text`, the next
  `text` out, which is again `join`'s; in `text: (replace: { text: (replace: { text, … })… })`
  the inner `{ text }` is the `text` being written. The book says a field that needs itself
  has no value, so each is `E-NEVER`, as `{ a: (h: { a: (h: { a }).v }).v }` already was. The
  library's text fields answered natively (`split`, `join`, `replace`, `format`, the text
  tests) now give no value when what they are worked out from has none (`no_value`), where
  they refused; and an `E-NEVER` says which name was read while it was being worked out
  ("perhaps line 1, column 83: `text` here needs `parts`, which is being worked out"). The
  printer was right to write each `replace` in a field of its own; `^^text` is the other way.
- **A name made in two parts of a `for` is one name, with both places** ("a `for` is one
  scope, so a name made in two of its `in` parts is said twice"), as a name said twice in one
  pattern is: the compiler's definition finder and `tool_names` both give
  `dims[k for [k, x] in a.dims for [k, y] in b.dims]`'s `k` the places of both parts. In
  `tool_names` a name the pattern (or an earlier part) made already is made again, not read.
- **The set of a `for`'s pattern `x: set` is worked out once a walk** (`within_set`,
  `walk_within`): it is worked out where the pattern is, never from the member, so it is the
  same for every member; a walk worked out a member at a time keeps it with the walk (not in a
  run of events, where a round may read names that grew).
- **`[].sum` is `0`** (OPEN_QUESTIONS 42 decided (a)): `Empty` says `sum: 0`, the store's answer
  for an empty list is `0`. `Cons`'s `sum` adds no `0` to a list with members. (Amended on
  `sum-zero-fix`, below.)

**Choices taken while building `sum-zero-fix` (OPEN_QUESTIONS 42 amended, 130):**

- **A sum starts from the `zero` of its members' set.** Each kind of number says its `zero`
  in the library (`number_zero`: `0`; `float_zero`: `-(0f64)` or `-(0f32)`, since IEEE's `-0 + x` is `x` for
  every float, as Rust's `iter().sum::<f64>()` starts from `-0.0`), a field like `abs`
  (`7.zero`, `2.5f64.zero`); a struct may give its own. A list known only by its set, `[M;
  _]` (a field `xs: [F64; _]`, a walk over one whose members are `F64`s), that may be empty
  sums to `M`'s `zero` when it is: `residual.rs`, `members_zero`, reads the members' set's
  `zero` as written. So `[F64; _]`'s sum is an `F64` and the Rust made is
  `.sum::<f64>()`, `[Int32; _]`'s an exact number from `0`. An empty list of members with no
  `zero` (a struct that gives none) sums to `0`, `Empty`'s own.
- **The empty list written alone sums to `0`** (`Empty: { sum: 0 }`): it is one value, the
  same in every set of lists, so its own `sum` cannot be each set's zero. That the empty list
  of `[F64; _]` sums to `0f64` and `[]` to `0` is the one place a list's set, not the list,
  decides a field; question 130 asks whether an empty list should carry its members' set.
- **Which field names a struct may write** (OPEN_QUESTIONS 129, decided (b)): no list of
  reserved names; a field a struct writes meets what the sets it is in say of it. `main` is
  a struct like any other: a program's top-level `sum` builds. `graph`, refused here at first,
  is gone (question 131): no field is the compiler's, so no name is kept back.

**Choices taken while building `lexer-speed` (no question needed; recorded here;
IMPLEMENTATION_LOG, "Lexer speed"):** none changes what a program means, and no library field
is answered natively; each is how the evaluator keeps or finds what it already had.

- **A whole number below 65,536 is made once** (`value.rs`, `small_num`): a count, a length or
  a position is made at every step of a walk, and an exact number is three allocations. The
  same number either way; only where it is kept differs. Arithmetic on two whole numbers that
  fit Rust's `i64` was already worked out with `i128` (CLAUDE.md, the Rust primitives).
- **A field's memo is looked into as its keys are spelt** (`Memo::get_first_spelt`), before
  anything else is asked of the field: a key is a char and the name, compared without being
  made. The shared keys (`memo_key_of`) are found through a small table by where the name is
  kept (`Ev::key_of`), the text checked, as the reads a lint notes are (`noted_cache`).
- **What a statement meets most is decided at once, as the long way decides it**
  (`Ev::meet`, `Ev::fits`): anything met with one value or a set the language comes with, two
  values, a value in such a set. Not while an export is read (its values may be read from it),
  and not for a value that is a map (a list's).
- **What is kept by where it is written assumes the program's tree lives as long as the
  evaluator** (as `AstRef` does): each text written is made once (`text_lits`), and where the
  arms of a `match` are in the text is worked out once (`arm_ranges`, for the lint of arms
  never taken).
- **A short view of chars has no key of its own text** (tried): keyed by the text it spells,
  a step of the lexer met again as the same value (`join` of the same first char for each
  kind), but every such step was then kept in the twins table: lexing 60,000 chars held 33 MB
  more for 3% fewer instructions. Taken out; a view is known by where it is kept, as before.

**Choices taken while building `eval-tail` (no question needed; recorded here;
IMPLEMENTATION_LOG, "`S: e` in a tail; the prover's chains"):** neither changes what a program
means or what is proved; each is how the evaluator does the same work with less of it.

- **`S: e` in the tail of a field is a tail too** (`eval_def`, `TailSet`, `tail_chain`): when
  `e` ends in a read of a field of a struct (`value: Nat: match n { …, _ => (C: { … }).value }`),
  the read is left to the field's work as a bare read is, and `S` is kept beside it. Once the
  read is worked out, `S` is met with its value at that step, as `refine` meets the two sides
  of the `:` (the same check, the same message, at every step, innermost first). A count down
  of 100,000 so written takes as many steps as one without `Nat:`; a step `S` refuses is empty
  as it was, and so is each step that reads it.
- **A step's given fields are worked out before the step goes on, as the check of its struct
  works them out** (`chain_check_keys`, `given_fields_fail`): a read one level deeper needs
  its struct first, and so finds a struct whose given field is empty or fails
  (`(up: { n: n + 1 }).value`, whose `n` needs itself) before reading on; the loop needed the
  struct only once the chain ended, and a chain that never ends went on until the budget was
  spent (2.5 GB, then the guard), where the deeper read had said at once that `up.value` is
  worked out from itself. Each step now does what needing the struct does there: where that
  check would begin (not for a struct met from inside its own field being worked out, not
  for one of a definition being checked around it, not past `MAX_NEST`), the fields the
  pieces that do not write the field read give are worked out inside it (pushed on
  `checking`, `choosing`, `outer_field`, cut as deep, a field it does not decide taken as
  having a value; whether a value is empty deeper down is asked where the struct is needed,
  at the chain's end); and where the check is decided already as maybe empty, or one of those
  fields is `never` or fails, that step is read as the deeper read reads it: the same answer,
  the same message, at once. (Worked out outside the check, plainly, as first built, `m.id`
  in `html.graph`'s `modal` worked out `m`'s `html` while `m`'s own `html` was being worked
  out, and kept the `E-UNSUPPORTED` that gave: branch `eval-tail-fix`.)
- **Each struct of a chain is needed with the checks around it in progress** (`tail_chain`,
  `struct_check_keys`): a read one level deeper needs its struct inside the check of the
  struct read around it (`struct_state` works that struct's fields out, the read among them),
  and there a struct of a definition being checked is taken as having a value. The loop
  needs each struct once the chain is worked out, innermost first; it now does so with the
  checks the reads around it would have begun, as found when each was read, pushed
  (`checking`, `checking_structs`), so a
  chain of one definition is checked at its outermost struct, as the deeper reads did, not
  once a step (parsing 10,000 chars of the prelude: 151,000 checks of a struct → 125,000).
- **A proof under local facts it never reads is the proof with none** (`Cx::prove`,
  `facts_apart_from`): the prover reads a truth only by its term, for the term proved and its
  parts, and the other facts by walking them all. So when the local facts are all truths of
  terms that are not parts of the term proved (and none is a contradiction), its answer is the
  answer with no local facts, and is kept and found in the memo that already kept those. A
  term's parts are made before it, so the walk that shows it does not go below the oldest
  term the facts are about, and stops (taken as reading them) after 256 terms. A chain of
  choices proved one link at a time (`fit_select`) proves each link under what the link above
  it chose, and now finds the links below proved. Checked by proving each such term both ways
  over the graph-compiler lib and `sections` tests (`GRAPH_CHECK_APART`, taken out).

**Choices taken while building `eval-cost-5` (no question needed; recorded here;
IMPLEMENTATION_LOG, "The evaluator's cost, round 5"):** none changes what a program means; each
is how the evaluator does the same work with less of it.

- **An `S: e` in a field's tail is read one level deeper while the evaluator is less than 256
  levels deep** (`SET_TAIL_DEPTH`), and in the loop of tail steps (`TailSet`) past that. The
  two give the same answer (the same value, the same error at the same step); the loop bounds
  the Rust stack of a long chain, the deeper read makes fewer checks after a short one
  (parsing 10,000 chars 13.52 → 13.16 G instructions). A long chain reaches the loop after a
  few steps and goes on there. A bare tail read is always the loop, as before.
- **What a literal writes an `id` is kept in the literal** (`Lit::place_id`), not in a table by
  its key; `field_end` asks a struct for its names last.
- **The plain collector's table is made at the size it last had** (`Ev::collect_nodes`).
- **The event collector follows every scope, as before** (tried and taken out: not following
  the scopes of a struct that reads them no more). In a program kept for a run of events a
  copy or a meet of such a struct works its fields out again in those scopes, in a later
  round, so what they hold is in use while the struct is: the cut emptied structs a copy then
  read, and TodoMVC's kept program sent nothing where compiling it again sent a `Removal`.
  The two counters' page keeps growing (+0.3 MB an event) until a page node kept as data
  holds no scope, or such a copy takes the fields it does not change as they are
  (OPEN_QUESTIONS 132; built on `kept-copies`, below).
- **Names are looked up as before** (tried: a 64-bit filter of each scope's names asked first;
  no fewer instructions).

**Choices taken while building `kept-copies` (OPEN_QUESTIONS 132, decided (b); no further
question needed; recorded here; IMPLEMENTATION_LOG, "Kept copies"):** no meaning changes; the
kept program gives what compiling it again gives (`kept_agrees`, also with a collection after
every event).

- **A copy or a meet in a program kept for events takes the fields it does not change as they
  are** (`Ev::settles_copies`, `settled_fields`): the rule of the plain way of working out
  values, with its limits (only fields written by a piece in a place, kept for every way to
  read, one value known; none when such a piece has conditions or a rule). Not in the program
  the runtime compiles again for each event (what the kept one is checked against), nor inside
  a choice made as the program runs, while only sets are asked, or lowered.
- **Each field so given is put where the first piece that wrote it was** (`make_struct`), and
  a field given its value where a literal writes it is listed where that literal writes it
  (`events.rs`, `field_order`): a copy's fields come out in the order they were written, as
  when they were worked out there (the todos page's `Insertion` listed its fields in another
  order otherwise).
- **The event collector follows a finished struct's pieces into their scopes only where a copy
  or a meet may work a field out again** (`Marks::scopes_read`). Of a struct whose every field
  is worked out and kept, with no rule and no condition left (`reads_no_scope`), and no field
  that `twin_still` works out again in a later round (`log_fields`), the scope of a piece
  written in a place is followed only when the piece writes a field whose statement reads
  another field of the struct (or the whole value), or whose value is not one a copy takes as
  it is; no copy reads the others again. A walk worked out whole is not followed into its
  scope either (as in the plain collector). The two counters' page then holds no earlier
  round's nodes (RSS 557 → 143 MB over 1,000 clicks).
- **What the cut lets go of can never give another value**: a struct the event collector
  emptied is not taken for a twin again (`forgotten`, as in the plain collector), and each of
  its fields whose work read the log keeps an error in its place (`E-LET-GO`) instead of being
  worked out again from a later round's names. (A meet with a struct one of whose fields has
  the spelling of a name such a field reads, or a `:`, which keeps its pieces as written, would
  work it out again there.) Neither TodoMVC nor the counters reach one, counted over 120 and
  200 events with a collection after each.
- **A twin held weakly is kept in use for the 8 rounds after the one it was made in**
  (`WEAK_ROUNDS_KEPT`): before the cut every earlier round stayed alive through the scopes,
  and a page whose rows go back and forth found the values of two clicks ago as twins (the
  diff of TodoMVC's rows); with the cut they were freed and those diffs were worked out again
  (twice the fields a round). Bounded, as the twins held strongly are (`ROUNDS_KEPT`).
- **The values with an identity that the runtime's last walk met, and the fields its values had
  at their last steps, are roots of the event collector** (`ins.things`, `ins.pasts`): the
  runtime reads them again at the next event.

### Choices taken while building `fstring-template` (OPEN_QUESTIONS 137 to 139; recorded here)

- **`f"…"` is `Template: { template: "…", values: [ … ] }`**, in the Rust parser
  (`parse/holes.rs`) and in `parse.graph` (`parse_template_node`) alike. A hole's `template`,
  `values` or `text` is written with one `^` more (it was `text` and `with`). `t"…"` is gone
  from both parsers, the formatter, the `graph!` prefix spacing and the highlighters
  (terminal, web, book, tree-sitter: `template_start` is `f"` only).
- **`Template: { template: Str, values: List, text: Str }`**, its `text` provided (Rust's
  `format!`, the same `ProvidedOp::Format` as `format`'s `value`, reading `template` and
  `values`). No member is named `value` (question 139). `format` is unchanged.
- **A template is a `Str`** (`templates.rs`), as a list is a struct made with `Empty` or
  `Cons`: the evaluator knows one by `Template`'s provided `text` among its pieces. Nothing
  is converted. `fits` asks a set of texts about its text (and a set of structs about the
  template); `meet` with a set of texts gives the template itself when its text is in the
  set, no value when none is, else the template with a `text` given beside the provided one
  (the provided answer meets it: `narrow_template`). Native steps on texts look through it
  to its text: the provided `split`/`join`/`replace`/`contains`/… (the library's `get`, and
  each member of `join`'s `parts`), comparisons, a text's fields it does not have itself,
  holes, map keys, regexes (through `fits`), showing,
  the card, `set_text`, `to_desc`, `term_of`, `materialize` (Rust is given its text), and the
  data handed out (`look`, events' `data_of`, syntax data, postlude texts), and what is left
  for run time and given to Rust (`left.rs`, `lower.rs`'s `field_for_rust`, a run-time choice
  of templates is a choice of texts). A twin's key goes by a template's parts, not its text:
  the text follows from them, and working it out to key a twin read fields still being worked
  out (the page's button `body: f"{count}"` came out with no text).
- **A struct set met with a template narrows by what the template holds** (its pieces after
  `Template`'s: the givens it was written with), and the result is no template:
  `Html: f"…"` is an `Html`, markup, not a `Str`. So html.graph's `words: Str` arms never take
  an `Html` and `joined_texts` never glues one, with no special case. `Html: { content_type,
  template, values, html, display: html }`, its `html` from `format`.
- **Elements are written with an f-string**: `Element: e: Html: f"<{e.element}{(attrs_of: { el:
  e }).attrs}>{[inside for [\"body\", inside] in e]}</{e.element}>": { element: Str, … }`
  (`VoidElement` alike). A hole reads `e.element`: the f-string's braces are not the element's.
  With no `value` on `Template`, an element's `value` attribute is its own.
- **A template's `text` is not checked where the template is needed** (`strict.rs`): it is
  worked out where it is read, as a list's derived fields are, through the template needed
  (`read_struct_field`, so a template met before with the same parts is its twin), and kept
  as it is: a set of texts with no term (`f"{p}{Str}"`, every hole a set) stays that set,
  never made one member given later (making one cost the lexer 1.3 G instructions and 55 MB
  of terms over 60,000 chars). Such a template goes through a `match` or an `is` as that set
  (`matching.rs`), as the set itself did; a native step reads its text needed (`as_text`).
- **A set that may hold structs is asked about a template as a struct too** (`fits`), but a
  set read through a name (`Lazy`) or made from a list (`Listed`) is looked through first: the
  lexer's `Symbol: in operators.symbols` holds texts only.
- **The events lowering** (`graph-codegen/src/events.rs`) writes an `f"…"` where it is written
  as its text (`format!`, `lib_value` of `Template`), and makes it a struct only where it is
  narrowed by a struct set; `format` stays as it was. The Rust it writes is the same.
- **The notebook shows a template as the text it is**, with no preview of its own; an `Html`
  previews as a page.

### Choices taken while building `names-cleanup` (OPEN_QUESTIONS 133, "Names"; recorded here)

- **A quoted name is a name** (`"data-row": "4"`), wherever a statement's name stands (a
  field in braces, a statement of the file) and after `.` (`row."data-row"`, `."data-row"`).
  It is the plain name with the same text: both parsers make the same `Name` of it (the Rust
  parser in `left_of` and `field_name`, `parse.graph` in `parse_left_of` and the `.` steps),
  so `"title"` is `title` with nothing further to say. A text after a `for` in braces stays a
  value (`{ "x": v for … }` writes the field whose name is that text), and a text in a
  pattern stays a text (`"" => …`). A name that is no word is shown quoted
  (`graph_syntax::book::name_text`: the evaluator's values, the syntax tree's text). `-`
  outside quotes stays subtraction.
- **A word of the language straight before a statement's `:` is a name** (`label: { for:
  "q" }`, `match: 3;`), read with `.` as any word after `.` already was (`label.for`). This
  is what `id` already did, made one rule: every word of `parse_reserved` but `id` (which
  stays the field `id` through `left_of`, unchanged). `for` alone, or as a value, is still
  refused; the error corpus's "word the language keeps" is now `x: for + 1;`. Inside the
  braces such a field is read through the value's name (`v: { for: Str, x: v.for }`), as an
  `id` field is.
- **No `type_`-style names.** `type_`, `for_`, `min_`, `max_` became `type`, `for`, `min`,
  `max` in every program, library and test; `html.graph`'s `attr_name` is `_` for `-` only
  (and `notebook.graph`'s JSON keys are written as spelt, through `json_text`, since a quoted
  name may hold a `"`). The port parser's `input_`/`port_`/`outside_` (which dodged the HTML
  library's `input`) are `written`/`port`/`outside`. The host's own `outside_`, `uses_`, … in
  `tooling.graph`'s programs are not workarounds for a target and stay.
- **The generator writes a keyword as Rust writes such a name.** One list,
  `graph_compiler::rust_keyword` (include.rs's module names, the generator's `is_keyword`,
  `events.rs` and `runner.rs` read it). The generator makes a program's names as they are
  spelt; `post::raw_program_keywords`, its last pass, takes a keyword for a name where Rust's
  grammar has no keyword (after `.`, `::` or `fn`, before a single `:`, alone between `{`/`,`
  and `,`/`}` in braces; and `type` with no name after it, as before) and writes it raw
  (`r#type`), or, for `self`, `Self`, `super`, `crate`, with a `_` after it (`self_`), a
  rename it owns. The tidying passes before it see names as spelt. Locals and template `fn`s
  keep the generator's own `for_`. A name Rust cannot spell at all (a quoted name with a `-`)
  is refused where Rust would see it, `E-UNSUPPORTED` "not built yet" (`generate`), instead of
  a panic; an HTML attribute so named is folded into the page's text and never meets Rust.
- **HTML's pattern-named attributes are rules in `html.graph`** (`PatternAttributes`, given to
  `Element` and `VoidElement` with `:`): one rule over `r"(data|aria)_.*"` whose set is a
  `match` on the name: ARIA's states and properties (WAI-ARIA 1.2) by regexes of their names,
  `AriaBool` (true/false), `AriaTristate` (`Bool | "mixed"`), `aria_current`,
  `aria_invalid`, `aria_haspopup` and the token attributes, `AriaInt`, `AriaNumber`; any other
  name (`data_…`, the other `aria_…`) `Str`. (Built first as a rule per set, the text rule
  leaving the typed names out with `!=` each; reading the set out of a table with `get` over a
  struct of sets left the rule undecided, "or nothing". Branch `names-cost` made it the one
  `match`.) An ARIA `Bool` is written as a text (`aria-hidden="true"`), in `attr_value` and
  its Rust mirrors (`commands.rs`, `events/page.rs`). The underscore spelling is the library's; a quoted
  `"data-row"` is written out as spelt and no rule is about it. The full table of HTML's
  attributes and `x_attrs` are the components work (ROADMAP §1a).
- **Highlighters**: a word of the language or a quoted text straight before `:` is drawn as
  a name (terminal, web notebook, book); tree-sitter's `statement`/`entry` take a
  `_keyword_name` (each keyword aliased to a `name` leaf) and a `field`/`field_name` step
  takes a `quoted`, with highlights for both. The tree-sitter CLI was not at hand: the grammar
  is printed and checked as committed, not generated or run.

### Choices taken while building `member-reads` (OPEN_QUESTIONS 139, phase 1; recorded here)

- **Which `{ k: T for k in S }` is a rule.** A rule as before when `S` is a set of texts that
  cannot be listed; now also when the `for` has one `in` part, its pattern is a bare name and
  `S` is a set that is not walked: a struct that is not a list (`Money`; a struct is walked
  only as `k: v in s`, so a bare name over one was refused before), a set of numbers that
  has no end or is not whole (`Int`, `Nat`, `F64`, `Int: % 2 == 0`), a tag, a comparison or
  a test (`> 0`), a union with any member that is not a name. Still walked: lists, ranges and
  number sets that end, `in xs`, unions of names (`"a" | "b"`), sets of lists, and `_` (a
  field nobody narrowed, read while only sets are asked, may be a list once given). No
  program that built before changes meaning: each new case was refused before.
- **`x[k]` by kind of key.** A text, and a whole number from 0, are read as before
  (`read_by_name`, then the list's position): exactly `.name`, with the same errors. A name
  nothing gives and no rule is about stays `E-NO-FIELD`, the "lint" 139 keeps. Any other key
  of a struct that is not a list (a number below 0 or with a fraction, a struct, a tag, a
  set) is the member its rules give (`rules.rs`, `member_of_named`): what each rule whose
  keys hold the key writes, met; `None` where none is about it. A list keeps every read it
  had (`xs[-1]`, `xs[i]` with `i` given by Rust): lists are untouched (Cons/Empty).
- **A name read under a rule over numbers is its number**: `fib[30]` goes through
  `read_by_name` as the field `"30"`, and a rule whose keys are not texts is asked about the
  whole number the name spells (`rule_key_of_name`); `k` stands for the number.
- **Members are kept in the struct's own memo** (`kept_member`), under a key no field's
  name can be (`\u{2}`, the way it is read (`memo_prefix`), then the key's kind and value),
  so the collector, `forget` and the busy checks treat them as they treat fields. A member
  read again while it is worked out has no value (`E-NEVER`). Not kept: keys that are not a
  number, a text or a tag with nothing in it (a struct key is worked out again on each
  read), and anything in a run on events (`vol_on`, `ins`), whose rounds keep what each
  read: there a member is worked out each time it is read.
- **A set as the key.** A union of values gives the union of the members at each (each
  read as `x[v]` is, names included: `p["x" | "y"]`). Any other set (or a key given by Rust)
  is put for `k` as it is, narrowed to the rule's keys, with `None` beside it where only some
  of it is (`Fit::Partly`) or where the program decides as it runs (`Fit::Test`). A rule
  that reads its own members at such a key again inside itself (`fib[Nat]`) would need the
  next without end: refused as not built (`rule_sets_open`), never worked on.
- **Key given by Rust** (`double[n]`, `n` an input): worked out by the evaluator as a choice
  of the member and `None`; it has no Rust form yet (phase 2: a `fn`, or a method).

### Choices taken while building `match-narrowing` (no question needed; recorded here)

The rule (book, Match): **inside an arm, the name matched is the arm's part of it.** Where the
value matched is written as a name or a field read (`n`, `x.y`), the arm's result reads it as
the part the arm takes, in the arm's set and in none of the sets of the arms above, the flow
of question 123's (b) applied to the name itself (TypeScript and Kotlin narrow a variable
after an `if`/`when` test the same way). `match n { 0 => 0, 1 => 1, _ => fib[n - 1] + … }`
over `Nat` then reads `fib` at keys of at least 1: the same as naming the arm (`m =>`).

- **Not a new name** (`Frame::Narrowed`, `val.rs`): the arm's scope says that the name, or
  the field `f` of one value, reads this value there. The name is still resolved as before
  (`meaning` is unchanged, so go-to-definition and the hover still find the field), `^n`
  still names what the nearest `n` hides, and the read itself is still made (`field`), so
  what notes the fields a field reads sees it. A name the pattern makes hides it as before.
- **A field read is matched by its value**: `x.y` read in the arm is narrowed when its `x`
  is the same struct (or the same value given later, the same term) as where the `match` read
  it, so a nearer `x` that is another value is not. Looked for only in scopes that hold such
  a narrowing (`EnvNode::narrowed_fields`; `Root::Scope` is a `u32` so that the flag costs
  `EnvNode` nothing: 80 bytes as before).
- **Only where there is a part**: a value that is one value (a scalar, a struct, a list)
  goes whole to its arm, and nothing is pushed; nor where the arm's result does not read the
  name (`expr_free`). The arm's own set is met in (`own_part`) only for a value given later
  and a pattern that is a set (`> 0`, `Int8`, `m: Int8`); a pattern that takes a value apart
  names its pieces instead.
- **The same in Rust**: the narrowed value is the term matched in the narrower set (the
  `Cast` an arm's new name already had), so the Rust read is the same read, now known to be
  in range: `fib[n - 1]` is a call of the rule's `fn`, as with `m`.
- **`None` at an operator, named** (`why_none`, `eval.rs`): where an operator refuses
  `None` and a side is a member read (`h[n]`, `xs[i]`) that may be `None`, the error says
  that read may be `None`, which keys the read may be at, and which its rules are about (or
  that a position no member is at gives `None`), with `match` or `or` as the help.

## 8. Tooling as one graphlang program

**Status (branch `tooling-1`, 2026-12-01).** Built: `tooling.graph`, in the library after
`parse.graph` (`crates/graph-compiler/src/book/tooling.graph`): names and scopes
(`tool_names`: `defs`, and `uses` each with the definition it means), what the text alone says
is wrong (`tool_diagnostics`), the check of one definition (`tool_check`, `tool_checks` for a
file), going to a definition and to its references (`tool_definition`, `tool_references`), and
the outline a file shows the files around it (`tool_outline`). Branch `tooling-2`
(2026-12-01): the hover card (`tool_hover`), completion (`tool_completion`), the names of a
file (`tool_symbols`) and the language server (`crates/graph-lsp`, `cargo graph lsp`), whose
answers are written in the language (`lsp.graph`); the choices below. `program_errors: { path,
statements }` is new, provided beside `program_of` (`programs.rs`). Tests: `crates/graph-compiler/tests/sections/tooling.rs` (names
against the compiler's own lookup, `definition::noted_uses`; diagnostics against `cargo graph
lint`'s error corpus; an edit re-checking only what it touched; definition and references).
Coverage and speed: IMPLEMENTATION_LOG, "tooling.graph". Not built: TODO.md, "tooling.graph:
what is left". Branch `repl-tooling` (2026-12-01): the web REPL's editor questions on the
queries, over a host shared with the language server (`graph_tool_host`); the choices below.

### Choices taken while building `tooling-1` (no question needed; recorded here)

- **What a file sees around it is given, as an outline** (`outside: [ToolEntry; _]`): each
  name of the library's files (and of the files a file includes), with the fields its value
  has (`fields`, with their places), the names it gets fields from (`from`: the other names
  of its `:` chains and its copies) and whether it is an id or a set (`tests`). The outline is
  worked out in the language from a file's statements (`tool_outline`), once, by whoever holds
  it (the editor's host; the test binary, a file at a time: the library's data at once is more
  than the evaluator's memory guard). The library is not reached from inside the library: it
  has no name of its own as a value.
- **A query takes the statements, not a `SyntaxFile`:** a `SyntaxFile` value works its
  `program` out where it is held, which holding a file's data must not do (found: the data of
  `events.graph` as a `SyntaxFile` does not build, its `program` reads names of the library's
  own scope). `ToolFile: { path, statements, outside }` is the file the queries are given.
- **The kinds of definition are ids**, `ToolTopName`, `ToolFieldName`, `ToolPatternName`,
  `ToolValueName`, `ToolLanguageSet` (`Number`, `Str`, `Id`, which no statement writes, are
  listed in `tool_language`). A `ToolDef` has every place that writes it, each a
  `ToolPlace: { path, place }` (a field of the left of `:` is written in another file when
  the left is the library's).
- **The lookup follows the evaluator's frames**: a definition's braces in every piece of its
  `:` chains share one scope (and the value's name, `r` of `Room: r: { … }`); braces on the
  right of `e: { … }` see `e`'s fields, which their own hide (one scope for `^`); a file's own
  names are one scope and the files around another (so `^name` in a file reaches the
  library's); a pattern name is read when any scope says something about it; a name on the
  left of a statement in a pattern is the scope's own unless only a scope outside says
  something about it and no statement of the scope writes it on its own.
- **Where it differs from the compiler on purpose:** a field's places are those of the
  braces' definition (and the left of the `:` they are on the right of); the compiler names the
  field of the value it was working out, so a narrowing elsewhere (`k: Room: { w: 3 }`) is a
  place of `Room`'s `w` too. The agreement test asks the text's places to be among the
  compiler's.
- **Diagnostics are the parser's form, `SyntaxDiagnostic`** (one form for whatever pass finds
  them; `SyntaxFix` for the edits), places in the file. A name nothing is there for gives the
  name one slip from it (`tool_closest`, Levenshtein's distance as the compiler's `closest`
  measures it, the first in order of the closest) as a fix, or what another language's word is
  called here (`tool_other_word`, the compiler's table, now in the language). The
  `W-PATTERN-NEW-NAME` slip is said where the near name is an id or a set by its text (`id`, a
  bound, a range, a regex, a union, a narrowing with no braces); the compiler asks its value.
- **A walk notes, not returns, what it finds**: one list of `ToolUse`, `ToolDef`,
  `ToolUnknown` (a name nothing is there for, with the scopes around it),
  `ToolClash` (a value's name written as a field too) and `ToolSlip`, read apart by their
  ids.
- **`tool_check: { path, def, reads }`** is given a definition's statements and those of the
  names of the file it reads, and what those read (`tool_closure`), in the file's order; its
  `errors` are `program_errors`' placed in `def`. `program_errors: { path, statements }`
  (provided beside `program_of`) works out each name of the program and keeps what stops one,
  as a `SyntaxDiagnostic`; an empty name is told at its first statement. It is a struct of its
  own, not a field `errors` of `program_of` (tried first): a struct that holds the program
  works the program's names out where it is needed, and the first error stopped it.
- **The files around are looked up by halves** (`ToolIndex`: their names in order, made with
  the library's `sorted`, and the entry of each): every name a file reads that its own scopes
  do not make is looked for among the library's few hundred names. The tools' own lists are
  typed `List` where they are handed from step to step (a `[Str; _]` given was checked member
  by member at every step, as parse.graph found for its tokens).
- **A value's fields** are those of each name reached through the entries' `from`, each once
  (`tool_from_closure`), merged once: asked name by name with the names already seen as part
  of the question, the same names were worked out again on every path.
- **A near name is looked for only in a diagnostic:** a `ToolUnknown` keeps the scopes around
  it, and `tool_unknown_diagnostic` looks for the closest name among them.
- **No condition in a `for`**: the queries filter with a struct that gives `[x]` or `[]`
  (`tool_read_at`, `tool_reads_def`), as a `for` keeps only what its pattern fits.

### Choices taken while building `tooling-2` (no question needed; recorded here)

- **The hover card is `tool_hover: { file, text, at }`**, a `ToolCard`: the name, its
  `ToolDef` (what kind of name, the places that write it), `tests` (its statements say it is
  an id or a set), `doc` (the `///` lines of each statement of the name, a blank line between
  two, as the Docs view joins them), `sets` (the names of the `:` chains of its statements'
  rights, as `inspect.rs`'s `narrowed_names`, but not the name itself nor the name the
  definition gives its value: `r` of `Room: r: { … }` is on the chain and is no set) and
  `definition` (the right of its first statement on one line, as the compiler's messages
  quote an expression: `inspect.rs`'s `definition_text`). The value of the name itself (what
  `inspect.rs` lays out at levels 1–4) is a value worked out, not text, and stays the
  compiler's.
- **The definition is cut from the text**, so the card is given the file's `text` (only the
  card and completion are: the other queries stay keyed by the statements alone). The
  compiler writes the text as written when it has the tree's chars, else the tree; the
  language has the text and no printer yet (formatting, ROADMAP §6), so it writes the text
  as written without its comments (a `//` after an even number of `"`) and without a `,`
  before a closing bracket (where the compiler writes the tree, which has none). A tree
  printer in the language replaces this when formatting is built.
- **A name of the files around has a card from the outline:** a `ToolEntry` now holds its
  `doc` and `sets` (`tool_docs`, `tool_sets`), so the card of `join` says the library's doc
  comment without reading the library's text; its `definition` is `None` (the outline has no
  text), and the editor goes to the place to read it.
- **Completion (`tool_completion: { file, text, at }`)** offers the definitions whose names
  begin with the name written before `at`: after a `.`, the fields of the value of the name
  before it when that is a name of a file (`tool_value_fields`, what braces on the right of
  it see), else the file's names, the outline's and the sets of the language. Nothing is
  offered where no name is begun (the library's eight hundred names at once are no help).
  The names of the scopes inside braces and patterns are not offered yet (the walk keeps no
  scope at a position).
- **The names of a file (`tool_symbols: { file }`)** are its statements that write a name, in
  order, each a `ToolSymbol` with its place, the place of its name and the fields its braces
  write.
- **The language server is a thin host (`crates/graph-lsp`, `cargo graph lsp`).** Rust reads
  and writes JSON-RPC, keeps each open document's text, maps positions (the editor's UTF-16
  units from 0, or chars when the client offers `utf-32`, to `SyntaxPos`, and back) and
  writes a value of the language as JSON (a struct an object, a list an array, `None`
  `null`). Everything else is the language: `lsp.graph`, in the crate, writes each answer in
  the protocol's shape over `tooling.graph`'s queries (`lsp_diagnostics`, `lsp_actions`,
  `lsp_hover`, `lsp_definition`, `lsp_references`, `lsp_completion`, `lsp_symbols`). It is
  not yet the `EventHandler` app below: the host asks one query per request of a kept
  program, which is what the app's rounds will do once a host feeds it events.
- **One kept program**, `lsp.graph` with the library's outline as a name (`outside_`): each
  request is `eval_expr` of a query with the document's `ToolFile` bound, so what a request
  works out (`tool_names` of a text) the next request about the same text finds. The outline
  is worked out once (`graph_compiler::book::tooling::library_outline`) and kept on disk
  beside the library's files, in a folder named by the library's text
  (`$XDG_CACHE_HOME/graph-lsp/library-<hash>`, `GRAPH_LSP_CACHE`), where an editor opens a
  place of the library. The program is made again after 200 edits (it keeps every value it
  was asked for).
- **Diagnostics are the parser's, the text's and each definition's check**
  (`tool_diagnostics`, `tool_checks`), each code and place once, the text's first (it has the
  fixes). A text the compiler's parser refuses is read by the language's parser (`parse`),
  which reads past an error, so the file's other statements keep their answers. Each fix of
  a diagnostic in the asked range is a quick fix (`lsp_actions`; `remove_comma` takes the
  `,` after the place, read from the text).
- **Cancelling** (decided F, as the web REPL does): one worker answers in order; a reader
  thread takes each message as it comes. An edit makes every waiting or running request about
  the document worthless, and so does a newer request of the same kind about it: answered
  "content modified" (-32801), a running one stopped at the evaluator's next step
  (`Cancel::within`). `$/cancelRequest` is answered "request cancelled" (-32800). The kept
  program is made outside every flag, so a cancel never leaves it half made.

### Choices taken while building `repl-tooling` (no question needed; recorded here)

- **One host for both editors** (`crates/graph-tool-host`): the kept program (the library,
  the host's own statements, the library's outline as `outside_`), a file's values in it (made
  once for each text, the last few kept), a question asked and its value written as JSON, the
  positions (`Lines`), and the outline kept on disk in a folder named by the library's text
  (`library_dir`, `outline_in`). The language server and the web REPL differ only in their
  answers' shapes (`lsp.graph`, `crates/graph-web/repl_tools.graph`) and their transport.
- **What is worked out of a whole file is a field of the file.** `ToolFile` has `names`
  (`tool_names`), `diagnostics` and `field_reads`, and the queries read `file.names` instead of
  making `(tool_names: { … })` again: a struct given the outline (a long list) has no twin
  key, so every query about the same text worked its names out again (TODO, "The language
  server"). A field is worked out once for each struct, and the host keeps the file while the
  text stays: a question after the first costs what it reads of the names, a few
  milliseconds. An edit is a new text and a new file (the per-definition `tool_check`s stay
  keyed by their statements).
- **A field read after a name** (`kitchen.area`) is answered in the language
  (`tool_fields_in`, `tool_field_use`): the field of that spelling of the name's value, as
  completion finds it (`tool_value_fields`); `tool_definition` falls to it where no name is
  read or written at the place, and `tool_references` of a field reads them. The field
  nodes are found once for each file (`field_reads`); a read is resolved only where it is
  asked (one at a place, or those of the field's spelling), since resolving each read of a
  file scanned its uses for each. A field of a field (`k.room.w`) and a field of a kind
  (`xs.len`, known from the value) have no answer here.
- **Completion looks the library up by halves** (`tool_index_begins`): the names of the
  outline beginning with the word typed are a run of the sorted index, from the first name
  not before it; asking `starts_with` of each of the eight hundred names took a second.
- **The notebook as one text** (`definition::tool_text`): the cells' lines in order, as
  written (so a statement's `///` lines are its doc, and a place of a cell is at the same
  column of the text); a command and a question left blank, a last statement's `;` put back,
  a cell that still does not read left blank; each question then written after the cells as
  a statement of its own (`__question_<k>:`, its text at its own column), so that its names
  are read too. Lines map back to cells (`Built::text_cell_line`). The host's question names
  are left out of what the page is shown.
- **What a file includes is around it.** The files a text includes (and those they include,
  each once) have their outline worked out in the kept program (`tool_outline`, once for each
  file text) and joined after the library's as the `ToolFile`'s `outside`: the page's
  examples include `html.graph`, `notebook.graph` and the units, whose names would otherwise
  be `E-NAME`s. An `include … as name` adds only the name.
- **The Rust path is kept where the tools have no answer or go past the budget.** A
  definition (and the card's name) is asked of the tools first; where they find nothing at
  the place (a field of a kind, a field of a field, a name the walk has no scope for) or the
  question goes past the evaluator's budget, the compiler's answer is given as before
  (`answered_by: "compiler"`, with `why`). The card's rows (the value at a level, worked out)
  stay the compiler's; its name, kind, uses, doc, sets and definition as written are the
  tools' when they answered. `inspect.rs` stays the card.
- **A question just after an edit takes the Rust path until the text is read.** Making the
  file of a new text (its names, its diagnostics) costs what `tool_names` costs: a few tens of
  milliseconds for the tour, 0.7 s for TodoMVC's notebook (1.8 million steps, spread over the
  evaluator's work of a struct: no one field is most of it; the file's own names looked up by
  halves and `outside` typed `List` were tried and saved nothing). So a definition or a card
  is asked of the file of its text only when that is made (`Made::Only`); the questions the
  page asks after each run (`/api/diagnostics`, `/api/symbols`) make it. Completion, asked as
  each key changes the text, reads the names of the file made last and the line being written
  as it is (`Made::Latest`). A question is never slower than the compiler's answer was.
- **The outlines of the bundled libraries are kept beside the library's**
  (`graph_tool_host::keep_included`, `ToolHost::keeping`): the server's outline job also
  works out `html.graph`'s, `notebook.graph`'s, the units' and the card's, so a worker reads
  them back instead of working them out (about a second for `html.graph`).
- **The web REPL's worker keeps the tools' program** (thread-local, made in about a quarter
  of a second in release, let go last when the worker is past its memory). It reads the
  library's outline from the server's folder (`GRAPH_WEB_CACHE`, else the user's cache under
  `graph-web`), which the server makes once in a child of its own (3 GiB, 5 minutes) on a
  thread, the first time a question needs it; meanwhile questions take the Rust path, and
  the tools-only questions answer `E-TOOLS`.
- **New questions of the page** (each in a lane of its own, cancelled as the others are):
  `/api/diagnostics` (`tool_diagnostics`, marked under the names after each run, each fix in
  the right-click menu), `/api/symbols` (`tool_symbols`: the names a cell defines, which the
  Docs pane's cell page and its "not built yet" list read instead of a regular expression of
  the page) and `/api/complete_at` (`tool_completion`, asked first by the editor's
  completion; the REPL's line completion where it offers nothing). The Docs pane's outline
  (`/api/outline`: the groups, the operators and the fields every value of a kind has) is a
  reading of values the compiler works out, and stays the compiler's.

### The hover card (branch `hover-card`, 2026-12-01; no question needed; recorded here)

The designer found the card "bad and unintuitive": a value printed inside its own field
again and again (`history: [{ …, history: [{ …, history: […` ), `?` for fields nobody
narrowed, horizontal rules and "from the library" sections. Asked for: a flat debugger view
by default, and a flow view whose columns read right to left, each a step the value is
narrowed through. The choices:

- **One answer feeds both views** (`/api/inspect`): `value`, the value as a tree (a struct's
  fields, a list's members; each field with where it is written, `at`, and the steps that
  say something of it, `said`), and `flow`, the steps the value is narrowed through, the most
  general first, each with its name, its place and what it says of each field it writes (the
  field's statement's right as written, on one line). The levels (Given, + Computed, +
  Library, All), the depth buttons and the sections (the library's groups, the prelude's
  sets, laws, "works with", "narrowed in this program", "used by", "about the value") are
  gone: every field is in the one list, and the flow says who wrote what.
- **The flow is the language's where it answers.** `tool_hover`'s `ToolCard` has `steps`
  (`ToolStep: { name, place, said: [ToolSaid; _] }`, `tool_steps`): the names a top name is
  narrowed from, through its `:` chains and its copies, in the order the compiler's pieces
  are (each name's own after those it narrows: `EventHandler`, `Html`, `Component`,
  `Thermostat`, `hall`), each once; a name copied with `..` says nothing of the fields the
  copying braces write (`w` of `bigger: { ..kitchen, w: 5 }`); a name that writes no field is
  no step; a value narrowed from a name written as an id or a set (`Int` under `Int32`) has
  no steps (it is a member, with no fields of its own). A name of the library has its fields
  from the outline and no text: the compiler's text fills them (`inspect.rs`, `flow_of`: the
  value's pieces, the pieces of one definition one step). A step only the compiler finds is
  put after the step it follows. The agreement test (`tooling::the_card_says_what_the_compilers_card_says`)
  now checks each top name's steps and the fields each writes against the compiler's flow.
- **A value that holds itself is `Self`.** A struct made of every literal of a struct it is
  inside (its pieces' keys a superset: the kind of the value, `same_kind`) is not written
  again: `history: [Self; _]` while compiling, `[Self; 3]` (each member `Self`) as it runs;
  a member opens on demand (its path in `Ask::open`). The rule is generic (a tree's
  `children: [Tree; _]` are `Self` too) and is the card's only: `{:#?}`, a copy and the
  messages still write values in full. Inside a set the card writes, the same holds
  (`Ev::text_selves`), and a value of the program inside another is its name (`to: score`,
  `Node::Named`, by the value's identity), opened on demand.
- **A field that cannot be worked out is `_`, never `?`** (`set_text`, everywhere): the set of
  every value, which the field's value is in; `never` where it has none. Most of the `?`s
  were inside the repeated `history`, which `Self` takes away.
- **Fields: a debugger's watch window.** One header line (the name, the sets it narrows,
  where it stands, the Fields | Flow switch), the doc's first sentence, then one row per
  field, `name: value`, names in a column as wide as the longest shown, values on one line
  (cut, the whole in the row's title, wrapped when the row is selected). A field nobody
  narrowed shows its set. A struct or list is closed, in its short form beside a caret left
  of its name (`▸ view {..}`; "Short forms", below), and opens in place into indented rows;
  what the server has not sent (a depth not printed, `Self`, a name) is asked for with its
  path open. A list of
  more than 100 opens by hundreds. Where a field is written (the step that narrows it last,
  else its statement) shows faintly on the row's hover. What the last event changed has a dot
  and "was …"; while compiling, "starts at …".
- **Flow: a table read right to left** (replaced on branch `flow-graph`: "Flow: a struct per
  step", below). Rows are the Fields view's rows; the first two
  columns the field and the value (now, a step ago, or while compiling); then a column for
  each step, the value's own braces first and the most general (`EventHandler`) last ("The
  order of the steps", below), each header `← name place ×`. A cell is what that step says of the field, shaded; the step that
  narrows it last more strongly. A step's column hides to a thin strip with its name upright
  (click to show it again). The view and the hidden steps (by name) are kept in the browser
  (`localStorage`, `graph.card.view`, `graph.card.hidden`, read and written in `try`). The
  value's column cannot be hidden. On a phone the card is the sheet across the bottom and the
  table scrolls sideways inside it.
- **Short forms (branch `hover-card-2`; the designer: nested values made the columns wide
  and stretched the card far to the right, "it should be like `{..}` … and then only show if
  you expand out the thing like a debugger in the leftmost side with a caret").** Nothing
  nested is written on a row, in either view or any column: a struct is `{..}` (`{}` with no
  field), a list `[3 items]` where its length is known, else `[..]` (`[]` empty); a set is
  its text with each group of more than one part closed (`None | {..} | {..}`; a group of
  one part stays: `[F64; _]`, `{ id }`), and so is what a step says in the Flow view
  (`div: {..}`, `match receive {..}`, `(format: {..}).text`; what is in quotes is left as it
  is). A caret left of the name opens the value into indented rows below, as a debugger's
  watch window does. Columns are capped (the value 26 characters, a step 24): a value longer
  than its column is cut with an ellipsis, and the whole value, on one line, is the row's
  title (shown on hover).
- **A set of texts is the texts it is, never a regex.** A set the compiler keeps as a regex
  it wrote (the texts a template writes: `display`, `html`) is written as the language writes
  such a set (`textsets::readable`, on the regex's tree, for any set of texts, not by field):
  the texts with each part that varies as its set, `f"<div><p>{Str}</p>…"`, a choice
  `"on" | "off"`, or `{"heating" | "off"}` inside one. Where a part is none of those (a class
  of characters, a repetition), it is `Str`, noted "some of the texts" (the row's title says
  the set was too intricate to write out). A regex the program wrote (`r"[a-z]+"`,
  `RegexV::written`) is written as written. Only the card does this (`set_text` with
  `text_selves`); the messages still write the regex.
- **Lengths** (and other whole numbers up to a sized type's far end) are written by that
  type, narrowed at the other end (`range_text`): a length is `Int64: >= 0` (the evaluator's
  bound below 2^63), not `Int: >= 0: <= 9223372036854775807`; `Nat` stays `Nat`. A list
  `set_text` cannot list is `List` (it wrote "a list worked out a member at a time").
- **The order of the steps (branch `hover-card-2`; the designer: `Thermostat`, the
  program's own definition, sat right of `Component` and `Html`).** Read left to right, the
  Flow view's columns are: the value; then the program's own definitions, nearest first;
  then the library's (and an included file's), the most general at the far right. Nearer is
  by the narrowing chain, not by file: a name the value's `:` chain or a copy in its braces
  names (`hall: Thermostat: Component: { … }`: `Thermostat`, then `Component`, in the order
  written) is one step out, a name those name one more, and so on (breadth first through the
  program's names). The library's names are taken from the nearest name of the program that
  reaches them, and from each along the library's chains, each name left of every name it
  narrows. So `hall: Thermostat: Component: { … }`, with `Thermostat: EventHandler: { … }`
  and the library's `Component: Html: { … }`, reads `hall`, `Thermostat`, `Component`,
  `Html`, `EventHandler`: `Component` is reached from `hall` itself, `EventHandler` only from
  `Thermostat`, a step further. `ToolCard.steps` keeps the most general first (the list read
  back): `tool_steps` (`tool_flow_near`, then `tool_flow_order` over the library's names) in
  the language, `order_flow` in the compiler's card, and the agreement test checks that they
  give the same steps in the same order. (Before, each name's chain was walked in turn, each
  name after those it narrows: `hall`, `Component`, `Html`, `Thermostat`, `EventHandler`.)
- **Flow: a struct per step, as the merged tree the steps are (branch `flow-graph`; the
  designer chose mockup (a) of five, "it keeps each definition looking like itself, nice and
  compact, a defined bit of functionality", asked for a graph library so it reads better and
  for the missing arrows, and: "the types are fundamentally a merged tree").** This replaces
  the table read right to left ("Flow: a table read right to left", above). The choices:
  - **The steps say the tree.** `ToolStep` has `from` (the names its statements narrow, as
    written: their `:` chains' names, then the names their braces copy; as an outline's
    `ToolEntry.from`) and `narrows` (the steps of the same flow among them; through a name
    that is no step, `k: Alias: { … }` with `Alias: Room;`, the steps that name narrows,
    breadth first, each once: `tool_step_narrows`). The compiler's card gives the same
    (`FlowStep.from`, `narrows`, `Ev::link_flow`), and the agreement test compares both for
    every top name (with a new text, two lines of steps meeting in `sq`, one through `Alias`,
    and a copy). `hall: Thermostat: Component: { … }`: `hall` narrows `Thermostat` and
    `Component`, `Thermostat` narrows `EventHandler`, `Component` narrows `Html`.
  - **Each step is drawn as written, compactly**: its head as its statement writes it
    (`hall: Thermostat: Component: {`, `EventHandler: h: {`: the name, then `from`), a row
    for each field it writes (`target: match receive {..},`, the card's short forms), `}`;
    above it where it is written (`cell 5`, or a "library" tag and `events.graph 65`). The
    value is a struct too, leftmost: its name, "the value" (or "what it is now", "while
    compiling"), and the Fields view's rows (carets open in place, ↑↓ select), each with a dot
    in the colour of the step that narrows it last (a ring when that step is hidden). A step
    has a colour of its own (eight, light and dark), on its border, its chip and its lines.
  - **The layout is ELK's `layered` algorithm** (`/vendor/elkjs`, already vendored for the
    Visualizer; run in its Web Worker), direction `LEFT` (the most general on the right, the
    value on the left), orthogonal routing (no line crosses a struct: the browser test samples
    every line against every box), `NETWORK_SIMPLEX` node placement (the value at the top and
    the graph about a fifth shorter than `BRANDES_KOEPF` left it). Cytoscape was not used: the
    structs are HTML (text, highlighting, carets, focus), so only the positions and the routes
    are ELK's; the lines are an SVG under them. It is laid out only when the Flow view is
    drawn, after the boxes are measured; a layout is kept by the shapes it was asked for (the
    boxes' sizes, ports and edges), so hovering, selecting and redrawing the same card do not
    lay it out again.
  - **The lines.** A merge line from each step to each step that narrows it (head to head,
    drawn clearly), and from the steps no step narrows to the value. For each field a step
    writes, a line to the nearer statements of it (on each line of steps towards the value,
    the first step that writes it again), else to the value's row: Events 7 has 21, among
    them `EventHandler.receive` → `Thermostat.receive`, `Html.text` → `Component.text` and
    `Component.view` → `hall.view`. They are **bundled**: the fields one step sends to one
    struct are one ELK edge (a trunk between two ports beside the boxes), with a lane beside
    each box and a tap from the lane to each field's row, port to port, so 21 field lines are
    8 trunks and the layout stays a tree with a few long edges, not a tangle. Each struct is an
    ELK node as wide as its box and its lanes (a lane 5 px). **Only the merge lines are
    drawn at rest (branch `flow-graph-2`; the designer: "it should only show arrows for the
    main struct names, then when you hover over a particular field, it should show that
    flow").** Hovering or tapping a field (in the value or in a step), or selecting a value's
    row with ↑↓, draws that field's lines alone (its trunks and its taps, its whole path) and
    marks its statements; hovering or tapping a step's head draws its merge lines strongly and
    the lines of every field it says, coming in and going out (what it takes and what it
    gives). Every field line is still laid out with the rest, so showing one moves nothing.
  - **Controls**: a chip for each step (nearest first) folds it to one line
    (`▸ EventHandler: h: {..} 7 fields`; its lines then leave from its head), as does the ▾
    at its head; "library" (and the key L) hides the steps not written in the cells; "fit"
    scales the steps down to the card's width. The folded steps (by name), the library hidden
    and fit are kept in the browser (`graph.card.folded`, `graph.card.library`,
    `graph.card.fit`; `graph.card.hidden` is no longer read). The card is as wide as the
    steps, up to the window (fitted: a wide card's 1040 px); on a phone, the sheet, the steps
    scroll sideways inside the card ("Scroll sideways for the steps, or fit them" says so) and
    the page never does. Keys as before; ↑↓ also light the selected field's lines.
- **A running page's card follows the page.** A page on events runs on the program as
  typed (`notebook.rs`, `start_live`): the values the Inputs pane gives are not its. Its
  card hands its events in again to that same program (`inspect.rs`, `with_live(&b.src, …)`),
  not to the program with the values given: there the topic `alarms`, given `[]`, was a
  list and no address, and Events 7's card stopped at `E-EVENTS: watch_hot's send has a to
  that is no address`.
- **Keys** (a pinned card): V the other view, ↑↓ a row, → opens, ← closes (or goes to the row
  of the value it is in), Enter makes the row's value the subject (Backspace back), H the
  history, T while compiling, `,` `.` a step back and forward, C copies, U, F12, D, R as
  before. 1–4 and + − are gone with the levels and depths.
- **The language server's hover** (`lsp.graph`, `lsp_card_text`) lists the fields flat, in a
  code block after the kind line: each field once, `name: what the step that narrows it last
  says  // step`, the most specific step first.
- **A touch screen: the ⓘ beside the name at the caret (branch `touch-cursor`, 2026-12-01).**
  The designer, on a phone: "when you tap to move your cursor, it cancels that due to showing
  the hover over", and "just scrolling and swiping around opens it up". The end of a touch
  (a tap, and a scroll or a swipe alike) opened the card at the caret 400 ms later, pinned,
  and the card took the focus: the keyboard closed and the caret was lost; the mouse events a
  browser sends after a tap opened the hover card as well. Now a touch screen has no hover:
  - Nothing opens a card from a touch: a tap, a scroll, a swipe, a drag or a finger passing
    over a name. The hover card follows a mouse only (`pointermove` whose `pointerType` is
    `mouse`, never the mouse events that follow a tap), and a tap on a value after ⟶ opens
    nothing (a click still pins it). A tap places the caret and keeps the keyboard, as in any
    editor on a phone.
  - The one deliberate way in is a small **ⓘ just above the end of the name at the caret**,
    shown after a tap (not after a scroll or a swipe), following the caret, gone while typing
    (back at the next tap) and when the editor loses the focus. Tapping it opens that name's
    card. Chosen over a long press, which is the phone's own (selecting text, and the name's
    menu here), so the two fight; and over "a tap on a name while the editor is not focused",
    which takes away the very tap that starts editing. The ⓘ steals no tap and says what it
    does.
  - On a touch screen with no hover (`(hover: none) and (pointer: coarse)`) or a narrow
    window, the card is a **sheet across the bottom**: full width, at most 70% of the height,
    a grip at its top; a swipe down closes it (from its head, or anywhere while what it holds
    is scrolled to the top; a sideways swipe stays the Flow steps' scroll), as does a tap
    outside it (that tap places the caret too). Fields and Flow both work in it, Flow
    scrolling sideways inside it. Scrolling the page neither opens nor moves it.
  - A desktop is unchanged: hovering opens the card, a click places the caret, Ctrl/Cmd+click
    and Alt+Enter pin it. The checks are `tests/browser/touch.mjs`.

### Choices taken while building `tree-sitter` (no question needed; recorded here)

- **The printer is a program of its own**, `editors/tree-sitter-graph/tree_sitter.graph`,
  not part of the library (every program would read its names). `cargo graph tree-sitter
  [--check] [<folder>]` evaluates it and writes `(tree_sitter: { lexer }).grammar_js` to
  `grammar.js` and `.highlights_scm` to `queries/highlights.scm`; `--check` writes nothing
  and fails when they differ (the test
  `the_committed_grammar_and_highlights_are_what_the_program_prints`). The host only hands
  in `lexer` and writes texts out.
- **The regexes are read where they are written.** A regex is a set of texts; nothing in
  the language gives the text it was written with (`f"{LexemeWord:?}"` is not built, and a
  `source` field would be magic). So the host hands the printer `parse.graph`'s statements as
  data (`tooling::statements_data`, the Rust parser's tree, as the outline is made), and the
  printer finds `Lexeme`'s statement, its alternatives in order (the `|` chain: the data form
  of `Lexeme.any_of`) and each one's `SyntaxRegex.source`. The operator tables,
  `parse_reserved` and the brackets are read as values (`operators.binary[o].rank`).
- **One rule per rank, as precedence climbing reads the tables** (`_rank_1` … `_rank_12`):
  a binary operator of rank r is `left op right` with the side it repeats on at rank r and
  the other at the next rank (`NonAssociative`: both at the next rank, so `a..b..c` is an
  error); a prefix operator reads its operand at its own rank when `RightAssociative`, one
  tighter otherwise; `a.b` and `xs[i]` have shapes of their own (as `parse.graph` writes
  them); a postfix operator that is binary too (`1..`) ends where no operand begins
  (`prec(1, …)`, so `match 1.. {` opens the arms). `is` takes a bound of its rank
  (`x is < 4`), as `parse_is_pattern` does. Precedence is the grammar's shape, not `prec`
  numbers, so tree-sitter refuses what the parser refuses (`a == not b`, `a -> b`). Nodes:
  `binary`, `prefixed`, `postfixed`, `field`, `index`, `section` (aliases of the rules of a
  rank).
- **A test with its subject left out** (`% 2 == 0`) starts with a binary operator tighter
  than a range that is not a prefix operator (`% * / +`, the parser's `parse_at_section`
  list, derived): a `section` at that operator's rank. The grammar allows it anywhere an
  operand of that rank goes; the parser only where a comparison may begin (lenient).
- **Tokens in `Lexeme`'s order**, so a tie goes to the earlier kind as in the lexer. The node
  each kind becomes is the printer's table (`ts_lexeme_nodes`: `LexemeWord` is `name`, …); a
  kind `Lexeme` gains without an entry stops the printer. The kinds `parse_token_step` skips
  (spaces, comments) are tree-sitter's `extras`. A number's suffix (`5km`) is a word written
  straight after it (`token.immediate` of the word regex).
- **Reserved words:** `parse_reserved` with `_`, `true` and `false` (what `parse_name`
  refuses), less the words no rule writes (`if`, `then`, `else`, `where`, `impl`, `static`,
  `any`, `export`): tree-sitter takes only tokens of the grammar as reserved, so `x: if;`
  reads as a name here (lenient). After `.` any word is a field (`handler.id`): the empty word
  set `any_word` there.
- **Texts with holes:** `f"` is one token (longer than the name `f`), then immediate
  pieces (text, escapes, `{{`, `}}`) and holes `{value:spec}`, the value read at the rank
  after `:` (a hole's `:` starts its spec, as `parse_hole_end` says). A hole's code may write
  a text in quotes as `\"…\"` (three programs do), read as `quoted` anywhere (lenient).
- **What tree-sitter accepts that the parser refuses:** an unknown escape (`"\q"`), `1e5`
  (the number 1 with the suffix `e5`), a reserved word no rule writes, a section outside a
  comparison, `\"…\"` outside a hole. Of the
  error corpus's 16 syntax mistakes, 14 are errors to tree-sitter (the two above are not).
  `match: 3;`, which the parser reads as a name, is an error here.
- **Highlights:** a later pattern wins (Neovim; the tree-sitter CLI's `test` too), so
  `(name) @variable` comes first and the narrower patterns after. The lists of keywords,
  word operators, symbol operators and brackets are read from the tables (`operators`,
  `surround`, `Lexeme`); `^`, `=` and the punctuation `;`, `,`, `=>` are the printer's.
  Capture names are Neovim's.
- **Checked** with the tree-sitter CLI 0.25.10 (the npm package's binary, in a scratch folder;
  nothing installed): `tree-sitter generate`, then every `.graph` file the Rust parser reads
  parses with no `ERROR` or `MISSING` node, and the highlight tests in `test/highlight/` pass
  (`slow::tree_sitter_reads_what_the_parser_reads`, run when `TREE_SITTER` names the CLI).
  `src/` (the generated parser) is not committed (`.gitignore`); `tree-sitter.json` (the
  grammar's name, scope and files) is written by hand.

- `lsp.graph` is an `EventHandler` app: `Opened`, `Edited`, `Asked` in; `Replied`,
  `Published` out; `editor: Entity`; `stdio: Host: { rust: "graph_lsp::Stdio", … }`; a `Doc`
  handler per open file (`text` from `Opened`/`Edited`, `file: (parse: { text, path: uri
  }).file`, diagnostics published when they change). Rust is only the stdio/JSON-RPC host.
- `tooling.graph` holds the queries, each a field: diagnostics, hover (the card), definition,
  references, completion (the value's own fields: a type is data), rename, code actions
  (`Diagnostic.fixes`), formatting (a printer in graphlang, today `show.rs`), semantic
  tokens, inlay hints (`file.program`). A query is given only what it needs, because its
  givens are its memo key (salsa's lesson): `check: { def, reads }`, never the whole file.
- The web REPL includes the same `tooling.graph` behind its own host, replacing `inspect.rs`
  piece by piece, with agreement tests until it is removed. **Begun** (branch
  `repl-tooling`, 2026-12-01; the choices above): definition, uses, the card's name, doc,
  sets and definition, the names' diagnostics, the cells' names and completion.
- The tree-sitter grammar and `highlights.scm` are printed by a graphlang program from
  `operators.*` and `Lexeme.any_of`, checked by parsing the corpus with both. **Built**
  (branch `tree-sitter`, 2026-12-01; the choices above).
- **Decided F (a):** a new event cancels the kept program's round still running; its
  requests are answered "content modified" (as salsa does). Values are never changed in
  place, so dropping a half-finished round is safe. Checked at the budget's step counter.
  **Built** (branch `cancel-round`, 2026-11-30); the choices taken while building it:
  - **The flag.** `graph_compiler::book::cancel::Cancel`: one flag shared between threads
    (an atomic), the host's for each request. The work is done `within` it, which makes it
    the thread's flag (a thread-local, so nothing is threaded through the compiler's
    entries and tests in parallel threads do not cancel each other). `Ev::spend` looks at
    it at each step (one load when a flag is there, a null test otherwise); once set,
    that step and every one after is `E-CANCELLED` ("content modified: a newer edit or
    request replaced this one"), exactly as every step after a spent budget is
    `E-TOO-BIG`, so no part of the compiler that tries another way on an error carries on
    past it. `Cancel::after_steps(n)` sets itself after `n` steps: the tests cut work at
    chosen step counts.
  - **What a cancelled request keeps.** Values are never changed in place, so what a
    request finished before the flag was seen is what a finished request keeps. But a
    part of the compiler that catches an error may try another way and find something
    else from it, so once the request is cancelled nothing more is kept (`Ev::keeps`):
    no field memo (neither a value nor the error: an `E-CANCELLED` kept as a field's
    answer was the first failure the tests caught), no name's value, no member of a list
    worked out a member at a time, no struct's strict state, no walk, no list fit, no
    pattern memo, no "this file checked clean". Emptying a memo is always safe (a memo
    only saves work), so these are the stores, not every cache.
  - **The event runtime puts itself back.** A cancelled round must leave the kept program
    as it was before the round started, so `App::handle` (and `handle_into`, `reply`,
    `show`, …) is a transaction when a flag is there (`App::cancellable`; nothing is
    copied without one): the runtime's own state (the run, places, what each handler
    heard, the pasts, the inputs known) and the kept program's names' values, its inputs,
    its ids and its topics are put back, and the program goes on in a round of its own
    (`vol_put_back`), so that no struct of the cancelled round, which read the longer
    inputs, is ever taken for one made later. The cancelled event is as if it had not
    been handed in: the host hands it in again, with the newer one. (Compiling the run
    again from the log instead does not work: the kept program lets go of the events its
    inputs hold.)
  - **The web REPL.** A session's requests are answered one at a time (its lock). Each
    request of a kind the page asks again and again (a run of the notebook, the previews,
    the hover card, a definition, the outline, the Runner's view) takes a number before it
    waits for the lock; a newer one makes the older ones of its kind worthless, and a run
    (an edit) those of every kind. One no longer wanted is answered "content modified"
    (409, `{"cancelled": true}`): at once when it gets the lock, by stopping its job when
    it runs (the warm worker reads `{"cancel": id}` on its standard input on a thread of
    its own and sets the job's flag; a worker of one job is killed), and in place of its
    answer when its job ended meanwhile, so the page never shows an answer older than one
    it asked after. The page asks a run at once on an edit (it used to wait for the run on
    its way) and ignores answers `cancelled`. The worker keeps no compile, expansion,
    tree or card program of a cancelled job. `Limits::cancel` turns it off.

## 9. What the core keeps

What narrowing means (field-by-field agreement, a type's `both` when it writes one, when a
set is empty); `match` splitting a set in order; the leaf kinds (`Rational`, the floats,
`Str`); `file.program`; fast paths with agreement tests (number sets, texts as `String`).

| Today | Becomes |
|---|---|
| `BinOp::Either`, an internal set | `either`, falling back to `Union: { any_of }` |
| `numset.rs` | the prelude's `Within`/`Congruent` with `both`/`either`; Rust as the tested fast path |
| `type: c` and `Sound` | `Checked: { valid_if: c }` |
| question 93's `.type`, `shape`, `reify`/`reflect` | nothing: a type is read as a value; `file.program` for text |
| `Closed`'s `fields`, `data`'s list of behaviour fields | read the type's fields directly |
| `inspect.rs` (the hover) | `tooling.graph` |

## 10. Names of sets

A set's name completes "x is …" (the book's Style page): a noun (`Range`, `Token`) or an
adjective/participle (`Checked`, `Keyed`), never a verb or a bare preposition. The rename
pass is in ROADMAP.md.
