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

## 1. The core idea: a type and a value are one thing

Everything boils down to sets. `{ x: Int32 }` is a type; narrowed to `{ x: 3 }` it is
data. A field nobody narrows is its set (question 95), so a type is read exactly as a value
is:

```graph
Between: { lo: Int32, hi: Int32 };
Between.lo                    // Int32
[k for k: _ in Between]       // ["hi", "lo"]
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
Union: union: { id, any_of: [_; _], has: { x: _, value: true is in [x is a for a in any_of] },
                either: … }: {
    k: (either_all: { of: [a[k] for a in union.any_of] }).value
    for k in Str: != "id": != "any_of": != "has": != "either"
};                                  // graphlang.graph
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
hold; a program that writes `lawful: true: (holds: { of: … }).value` does not build when its
type breaks one, as for the other families.

Other languages: CUE (types and values in one lattice, `&` is the meet, no user-defined
meet); Prolog's attributed variables (`attr_unify_hook`) and CLP(FD) (a library decides how
its values unify); CRDTs/Bloom^L merge by a join ordered by information (their "join" is
our `both`).

## 3. Sets of numbers in the prelude

**Question 124 H, decided (a):** a struct that writes `has` stands for the set of values it
holds (opt-in; said in the book as its own reading).

*Built (types-2), but for the sized sets: `Int32` stays `Int: >= …: <= …` (TODO.md).*

```graph
Excluded:  { id, at: Rational };
Within:    Span: Checked: { lo: Rational | Excluded | None, hi: …, has: …, both: …, either: … };
Congruent: Checked: { m: Nat, r: Nat, valid_if: r < m,
                      has: { x: Rational, value: x - m * (x / m).floor == r },
                      both: /* the Chinese remainder theorem (`congruent_both`), or never */,
                      either: /* the class that holds the other, else a Union */ };
a: Int: Within: { lo: 0, hi: 255 };     // UInt8, in numset's form
// to come: Int32: Int: Within: { lo: -2147483648, hi: 2147483647 };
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

`Sound: { k: true for k in r"type" }` made any field spelt `type` be `true`, a rule over a
spelling found by the evaluator by its name (`module_rule`). `Checked` says the same thing
explicitly, so `Sound` and `module_rule` go; each `type: c` becomes `Checked: { valid_if: c
}` or `c: true`. There is no single module rule: a rule is a statement a struct makes about
the structs it holds, at any depth, and `graphlang.graph` (prelude, `main.graph`, postlude)
is a struct like any other, so its statements about what it holds are how the prelude gives
every value the fields it should have (question 111).

## 6. The program's text as data

What was written and where is the one thing separate from a type (`5 + 5` and `10` are one
value, two texts).

```graph
// graphlang.graph, under `syntax`
Pos:        { line: UInt32, col: UInt32 };     // u32 in Rust, as LSP and rust-analyzer; col in chars
Place:      Span: { lo: Pos, hi: Pos };
Statement:  { id, at: Pos, left: Pattern, right: Expr, doc: Str | None };   // places relative to `at`
Expr:       Name | Literal | Read | Op | Prefix | List | Braces | For | Match | Error;
Op:         { id, op: Str, left: Expr, right: Expr, place: Place };
File:       { id, path: Str, statements: [Statement; _], errors: [Diagnostic; _],
              program: /* the program this text means: the one piece only the compiler provides here */ };
Diagnostic: { id, code: Str, place: Place, message: Str, severity: Error | Warning, fixes: [Fix; _] };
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
5. **Not written yet:** `statements`, `prefixes`, `longest_in`, `longest`, `without_prefix`,
   `past`, `postfix`, `braces`, `brackets`, `match_arms`, `closed_by`, `numeral` as a field
   of texts, `unquoted`.
6. **The operator tables (built 2026-11-28, branch `op-tables`).** `operators` in
   `graphlang.graph`; the Rust parser climbs by its own copy (`graph_syntax::book::operators`)
   and a compiler test (`operators_agree_with_the_parser`) checks the two entry for entry,
   both ways. As this section assumed: `operators.binary[op].rank` (a `UInt8`) and
   `operators.symbols`. Chosen while building:
   - An entry is an `operators.Fixity: { field: Str | None, rank: UInt8, associativity }`,
     Haskell's word for an operator's rank and grouping. `field` is what the operator reads
     (`+` → `add`, `<` → `cmp`, `:` → `both`, `|` → `either`, `-x` → `neg`); `None` where it
     reads no field of the values it is given (`and`, `or`, `not`, `is`, `in`, `..`, `.`,
     `[`, and `??`, which narrows the prelude's `otherwise`), so nothing claims a field that
     is not there.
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

## 8. Tooling as one graphlang program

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
  piece by piece, with agreement tests until it is removed.
- The tree-sitter grammar and `highlights.scm` are printed by a graphlang program from
  `operators.*` and `Lexeme.any_of`, checked by parsing the corpus with both.
- **Decided F (a):** a new event cancels the kept program's round still running; its
  requests are answered "content modified" (as salsa does). Values are never changed in
  place, so dropping a half-finished round is safe. Checked at the budget's step counter.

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
| `Closed`'s `of`, `data`'s list of behaviour fields | read the type's fields directly |
| `inspect.rs` (the hover) | `tooling.graph` |

## 10. Names of sets

A set's name completes "x is …" (the book's Style page): a noun (`Range`, `Token`) or an
adjective/participle (`Checked`, `Keyed`), never a verb or a bare preposition. The rename
pass is in ROADMAP.md.
