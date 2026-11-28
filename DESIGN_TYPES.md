# Types as data, and programs as data

Decided by the designer on 2026-11-28 (all recommendations accepted). This is the working
design for agents; the illustrated version is the "Programs as Data" page
(claude.ai artifact GzZcXXNKv94KEEiFcKe2gq). OPEN_QUESTIONS 93 and 124 hold the decisions'
history. ROADMAP.md orders the work.

**Status (branch `types-1`, 2026-11-28).** Built: `Checked` with `Sound` and `module_rule`
gone (§4, §5); `Union: { id, any_of: [_; _] }` in the prelude and a union's `any_of` (§2).
Not built, waiting on OPEN_QUESTIONS 125 (raised while building §2): `:` reading a type's
`both` and `|` its `either` (when they are read, what the answer keeps, a union's `id`,
whether only a type that writes `has` is met by its own), and with them the laws on samples,
`Span` and `Range` in the prelude, `Union` written by hand as a set, and the prelude's
statement that a union's other fields are read through its alternatives (the evaluator reads
them so today).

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

*Built: the prelude's `Union` and `Ev.any_of`. Waiting on OPEN_QUESTIONS 125: the statement
about `Union`'s other fields, `id` (today `Ev.id` reads through, so `Ev is Union` is
`false`).*

```graph
Union: { id, any_of: [_; _] };      // graphlang.graph
Ev: OnClick | OnKey;                // is Union: { any_of: [OnClick, OnKey] }
Ev.any_of                           // [OnClick, OnKey]
[a.id for a in Ev.any_of]           // the kinds
Ev.target                           // every alternative's target, as today
```

- The prelude states of `Union` that each field other than `any_of` is the `either` of that
  field over the alternatives, so reading a union through its members keeps its meaning.
- `any_of`, not `one_of`: `|` lets a value be in both alternatives (`match` gives it to the
  first, question 123); it matches JSON Schema's `anyOf`/`allOf`; `one_of` stays free for an
  "exactly one" union later. The name `any_of` is taken on a union, as `build` is on every
  struct.
- The list holds the sets themselves: a value nobody narrowed is its set, so walking
  `Ev.any_of` gives the alternatives and `x is a` tests one.

### A type's own `both` and `either`

*Not built: OPEN_QUESTIONS 125 (A: `Range: { lo: 0, hi: 10 }` is itself a `:` with a type
that writes `both`, whose arm `_ => never` would empty it; B: `both` given a type's sets; C:
`Span: { … }` as the answer loses `Range`'s check, `{ ..a, … }` keeps it; E: pieces and `|` of
values, and whether only a type that writes `has` is met by its own `both`). Also, `Range`
as written here does not build in a program today: `Range.valid_if` is `_ <= _`, and `_` has
no `cmp` (§4's comparison over sets is not built).*

```graph
Span: { lo: _, hi: _ };                               // a span of anything ordered: plain data
Span: {
    both: { left: _, right: _, value: match [left, right] {
        [a: Span, b: Span] => Span: { lo: [a.lo, b.lo].max, hi: [a.hi, b.hi].min },
        _                  => never,
    } },
    either: { left: _, right: _, value: match [left, right] {
        [a: Span, b: Span] => match a.lo <= b.hi and b.lo <= a.hi {
            true  => Span: { lo: [a.lo, b.lo].min, hi: [a.hi, b.hi].max },   // overlapping: one span
            false => Union: { any_of: [a, b] },                          // a gap: stays exact
        },
        _ => Union: { any_of: [left, right] },
    } },
};
Range: Span: Checked: { valid_if: lo <= hi };

w: Range: { lo: 0, hi: 10 };
w: Range: { lo: 5, hi: 20 };       // both → { lo: 5, hi: 10 }
w: Range: { lo: 15, hi: 20 };      // both → { lo: 15, hi: 10 }: Checked fails, empty
```

**Laws.** Pieces combine in any order and may repeat, so a type's `both` and `either` must
be idempotent, commutative and associative, and `either` exact (never a set bigger than the
two). The prelude states these as laws, as its operator families do (`laws: { … }` tested
on `samples`); a type whose operators break them does not build.

Other languages: CUE (types and values in one lattice, `&` is the meet, no user-defined
meet); Prolog's attributed variables (`attr_unify_hook`) and CLP(FD) (a library decides how
its values unify); CRDTs/Bloom^L merge by a join ordered by information (their "join" is
our `both`).

## 3. Sets of numbers in the prelude

**Question 124 H, decided (a):** a struct that writes `has` stands for the set of values it
holds (opt-in; said in the book as its own reading).

```graph
Within:    Span: { has: { x: Rational, value: lo <= x and x <= hi } };
Congruent: { m: Nat, r: Nat, has: { x: Rational, value: x % m == r },
             both: /* two classes: one class by the Chinese remainder theorem, or never */ };
Int32: Int: Within: { lo: -2147483648, hi: 2147483647 };
// Int32: >= 0 is both of Within { -2^31, 2^31-1 } and Within { 0, ∞ } → Within { 0, 2^31-1 }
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
Rust stack frames.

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
| `Only`'s `of`, `data`'s list of behaviour fields | read the type's fields directly |
| `inspect.rs` (the hover) | `tooling.graph` |

## 10. Names of sets

A set's name completes "x is …" (the book's Style page): a noun (`Range`, `Token`) or an
adjective/participle (`Checked`, `Keyed`), never a verb or a bare preposition. The rename
pass is in ROADMAP.md.
