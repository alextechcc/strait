# What a value already has

The fields the library gives every value of a kind.

Something computed from one value alone is a field of that value:

| On | Fields |
| --- | --- |
| a number | `abs` `floor` `ceil` `round` `binary` `decimal` `f64` `f32` `zero`, and `repr` `display` |
| an `F64` or `F32` | `holds`, `abs` `floor` `ceil` `round` `f64` `f32` `zero`, and `repr` `display` (all written in the prelude) |
| a list | `sum` `product` `min` `max` `sorted` `reversed` `enumerated` `pairs` `is_unique` `distinct` `counts`, the members at a key `take[n]` `drop[n]` `count[x]` `sorted_by[key]` `min_by[key]` `max_by[key]`, and `repr` when its members have one (`first`, `rest` and `len` are its own) |
| a text | `len` `trim` `upper` `lower` `chars` `int` `f64`, and `repr` `display`; written in the library: `lines` `trimmed` `number`, the member at a key `split[by]` |
| a Bool | `repr` `display` |
| an id | `repr` |
| a struct | `fields`, its fields seen as entries, the one member the core gives: `for [k, v] in s.fields` walks them ([Reading a field by its name](../data/reading-a-field-by-its-name.md)) |
| a value with entries | with the prelude's `Map`: `keys` `values` `len` ([Values that may be missing, maps and sets](values-that-may-be-missing.md)) |
| a set made from a list | `members` `len` |

```graph
line:  "  two words ";
shout: line.trim.upper;  // "TWO WORDS"
low:   [4, 9].min;       // 4
```

A struct of yours may have a field of any of these names: a field it writes meets what the
sets it is in say of that field, as any two statements about a field do. A struct
that is not a number, a text or a list is not given `min` or `abs` by anything, so
`stats: { values: [Int32; _], sum: values.sum }` has its own `sum`, and so may a program have a
top-level name `sum` (the program is a struct too). A list written as a record meets the
library's: `List: { len: 1, self[0]: 1, sum: 5 }` says two different sums, and has no value.
No name is kept back: the compiler gives no value a field every value has, so a field a
struct writes only ever meets other statements. `repr` and `display` are how a struct says
how it is written out. What an operator does is no field: `a + b` reads the prelude's table
`operators.add` at the pair ([Operators](../operators/README.md)), so a field named `add` is
data like any other.
A list holds its `len` and its entries at `0..len`; `first`, `rest` and the others are written
from them ([Lists](lists.md)).

`type` is not among them: it is a field name like any other, of any value. A struct type
checks its values with the prelude's `Checked` ([Conditions](../set-operations/conditions.md)):
`Span: Checked: { lo: Int32, hi: Int32, valid_if: lo <= hi }` holds only the spans whose `lo`
is at most their `hi`. The set a value is known
to be in is not a field: the REPL says it when asked for the value ([A REPL](../left/a-repl.md)).

Numbers, text, Bools and ids are not structs. They have the fields above, but do not fit
a struct pattern: `3` is not in `{ abs: _ }`, and `{}` is every struct, not everything.

Where these come from: a list's fields are written in the library's file, as fields of
`List`, and so is every struct of the next part but
`format` (`wrap` and `saturate` are not built yet). The rest are provided by the compiler: the fields of numbers, texts, Bools and ids and `format`.
A member of a text can be written too: a statement whose path begins with a pattern gives it
to every value the pattern fits, `(text: Str).lines: …;`, which names the text `text` (below);
`lines`, `split[by]`, `trimmed` and `number` are written so. A written definition is what its field means,
also when the program runs: the Rust made from a program may use Rust's own `str::split` or a
`Vec`'s length, which must give the same answer.

- `repr` and `display` follow Rust's `Debug` and `Display`. `repr` is a text that writes
  the value as you would write it in the language: `[1, "x"].repr` is the text `[1, "x"]`.
  `display` is a text for people to read: `"x".display` is `x`, without the quotes.
- **Every value can be written out.** `format`'s `{:?}` writes a struct's own `repr` when it
  gives one. Otherwise it writes the value's view: numbers, texts and Bools as written in the
  language, an id by where it is written (`OnClick`, `shopping → rows → 0`), a list as its members in brackets, and a struct as its data
  fields in braces (below: its `repr` and `display` are left out). The view
  is shallow, so that one line stays one line: the top level is written whole, then each
  level below it, one depth at a time, as long as the whole text stays within about 160
  characters. A depth that would go over is not written: each struct there is `{…}`, and
  each list `[… 3 members]`. A long list is written as its first members and `… 90 more`.
  `{:#?}` writes all of it, laid out one field a line with what fits on one line kept on one
  ([What a value is shown as](what-a-value-is-shown-as.md)). The REPL ([Seeing what is left](../left/README.md)) answers with the view.
- **`display` is chosen, never made up.** Numbers, texts and Bools have it. A struct has it
  only when it gives it, as a text computed from its fields, so `{}` of a struct without one
  does not build. A quantity ([Case study: units](../units/README.md)) could give
  `display: f"{amount} {unit.short_name}"`.
- **`fields` lists a struct's fields.** `for [k, v] in s.fields` walks them, a name and a
  value for every field the struct is known to have: given or computed, copied or from
  another piece, but not `self` or `fields`, which every struct has ([The whole value:
  `self`](../names/naming-the-value.md)): `fields` lists what a struct has beyond what `{}`
  has. Names that are numbers come first, in order, then the others in alphabetical order.
  The names alone are `[k for [k, _] in s.fields]`. It is the one member the core gives a
  struct (designer, 2026-12-03, "for now"): which fields a struct has cannot be said in the
  language.
- **Data and notation.** The fields named `repr` `display` `suffix` back the language's
  notation: the holes of `format`, and the suffix of a literal maker ([Literals](../operators/literals.md)). Every other field is data, `members` and `items` included. A
  walk lists notation and `build` too; `same`, `equal_by_fields` and `ordered_by_fields` leave
  them out and compare the data, and the view writes it. A value's entries are no fields:
  printed, they follow its fields, each written `self[key]: value`.
- **Comparing a struct of yours.** `==` and `<` read the prelude's tables `operators.eq` and
  `operators.cmp` at the pair, and no rule of them is about a struct of yours until you add
  one. `equal_by_fields` and `ordered_by_fields` are the members such a rule reads to compare
  the data fields one by one, in the order a `for` walks them:

  ```graph
  P: { x: Int32, y: Int32 };
  operators.eq[pair: { left: P, right: P }]: equal_by_fields[pair];
  operators.cmp[pair: { left: P, right: P }]: ordered_by_fields[pair];
  same_point: (P: { x: 1, y: 2 }) == (P: { x: 1, y: 2 });  // true
  before:     (P: { x: 1, y: 2 }) < (P: { x: 1, y: 3 });   // true: `y` decides
  ```
- `min` and `max` need a list known not to be empty: one in `NonEmpty` (`first` of the empty
  list is `None`, its entry at 0). `sum`
  does not: a sum starts from the `zero` of what is added, `0` for exact numbers, `-(0f64)`
  for `F64`s and `-(0f32)` for `F32`s (IEEE's `-0 + x` is `x` for every float, `-0` included;
  each kind's `zero` is written in the library, and a struct may give its own). A list with members adds them and no `zero`: `[2.5f64].sum` is the `F64` itself.
  The members are added as `first + rest.sum` writes it, the last first, which for floats is
  part of the value: `[1f64, 10_000_000_000_000_000f64, -10_000_000_000_000_000f64].sum` is
  `1f64` (from the front it would be `0f64`), and the Rust made adds them in that order too.
  A list that may be empty is a list of the members its set says, `xs: [F64; _]` or a walk
  whose members are `F64`s, and an empty one sums to their `zero`: `xs.sum` is an `F64`,
  `-(0f64)` when `xs` is empty, as Rust's `iter().sum::<f64>()` is. The empty list written alone,
  `[]`, is a list of no set's members, and its `sum` is `0` (`List` says so), as is an empty
  list of members with no `zero` (a struct that gives none).
- `sorted` puts the members in the order `<` gives ([Operators](../operators/README.md)). No two members
  may be `Unordered`, so a list of floats, which may hold a value that is not a number,
  is matched first. Lists compare member by member. To sort by a key, sort pairs of key
  and value, and keep the values: `[p for [_, p] in [[p.y, p] for p in ps].sorted]`.
  Where two keys are the same, the values are compared too, so they must compare.
- `int` and `f64` of a text are the number it spells (the `F64` nearest it), or `NotANumber`.
- `chars` of a text is the list of its characters, each a text of one character, in order. A
  character is a Unicode scalar value, as Rust's `char`: `"日本".chars` is `["日", "本"]`, and
  an `é` written as one code point is one character, but written as `e` and a combining accent
  it is two. A text's `len` is the `len` of its `chars`. Reading `chars`, a part of it
  (`cs[2..5]`) or its `rest` (`[c, ..rest]`) copies nothing: the list is the text seen from a
  position, as Rust's `&s[a..b]` is (the evaluator, and the Rust made, hold a text as Rust's
  `str`).

  ```graph
  word:  "naïve";
  n:     word.len;       // 5
  third: word.chars[2];  // "ï"
  tail: match word.chars {
      [first, ..rest] => rest.len,  // 4
      []              => 0,
  };
  ```
- `enumerated` is each member with its position, `[[0, a], [1, b], …]`: the same as
  `[[i, xs[i]] for i in 0..xs.len]`. `pairs` is each member with the one after it,
  `[[a, b], [b, c], …]`, one fewer than `len`. Each is a list, so they chain, and changing or
  choosing the members stays `for` ([Walking with for](../for/README.md)):

  ```graph
  ranked: thing.items.sorted.enumerated;             // [[0, …], [1, …], …]
  place[name for [i, name] in names.enumerated]: i;  // from name to position
  rises: [b - a for [a, b] in readings.pairs];
  ```
- `is_unique` is `true` when no two members are equal: each member is compared with `==` to
  the members after it, so the members must compare (a struct of yours compares field by
  field with a rule of `operators.eq` that reads `equal_by_fields`). It is how a list is said to hold no repeat, as a
  condition of the struct that holds it ([Conditions](../set-operations/conditions.md)):

  ```graph
  Users: { ids: [Int32; _], ids.is_unique: true };
  fine:  Users: { ids: [3, 1, 2] };
  ```

  `Users: { ids: [3, 1, 3] }` is `never`, and the refusal names the list
  (`` `ids.is_unique: true` `` does not hold). Rust given a list with a repeat refuses it in `new`
  and `update`, with a `HashSet` (or, for floats, a sort) that stops at the first repeat.
  The condition is written on the struct, not on the list's set: inside `xs: { … }` the name
  `xs` is the struct being written, so a set of lists cannot read the list it narrows
  (OPEN_QUESTIONS 88).
- `product` is the members multiplied, as `sum` is the members added; an empty list's is `1`.
  `distinct` is each member once, where it first appears, in order. `take[n]` is the first `n`
  members and `drop[n]` the members after them, fewer (or none) when the list is shorter.
  `count[x]` is how many members are `==` to `x`, and `counts` is each member once with how
  many times it is there, `[member, count]`, in the order the members first appear, so a
  member may be any value. Each is written in the library, as fields of `List`:

  ```graph
  rolls:  [3, 4, 3, 5, 3, 4];
  all:    rolls.product;           // 2160
  once:   rolls.distinct;          // [3, 4, 5]
  first:  rolls.take[2];           // [3, 4]
  later:  rolls.drop[4];           // [3, 4]
  threes: rolls.count[3];          // 3
  words:  ["a", "b", "a"].counts;  // [["a", 2], ["b", 1]]
  // the two most frequent, ties to the smaller: [3, 4]
  top: [n for [_, n] in [[0 - c, n] for [n, c] in rolls.counts].sorted.take[2]];
  ```
- **A key computation is named first.** `sorted_by[key]` is the members in the order of
  their members at `key`, least first, members with the same key keeping their order;
  `min_by[key]` and `max_by[key]` are the member whose key is least and greatest (the first of
  those, where several are). `key` is a rule the program names, read at each member:

  ```graph
  Person: { name: Str, age: Int };
  age[p: Person]: p.age;
  people: [Person: { name: "ann", age: 40 }, Person: { name: "bo", age: 7 }];
  young:  [p.name for p in people.sorted_by[age]];  // ["bo", "ann"]
  oldest: people.max_by[age].name;                  // "ann"
  ```
- **A text's members written in the library.** `lines` is the text's lines, as Rust's `lines`:
  cut at each `"\n"`, a `"\r"` that ends a line taken off, and no line after a `"\n"` that
  ends the text. `split[by]` cuts it at each `by`, as Rust's `split`. `trimmed` is the text
  without the white space at either end. `number` is the number the text spells (digits, a
  `.` and more digits, a `-` or `+` before), or `None`, which is matched or given a default
  with `or` before the number is read. Each is a statement whose path begins with a pattern
  over `Str`, `(text: Str).lines: …;`, which gives every text the member, as `(s: {}).self: s;`
  gives every struct its `self` ([The whole value: `self`](../names/naming-the-value.md)):

  ```graph
  input:   "3\n4\nx\n+7\n";
  rows:    input.lines;                                    // ["3", "4", "x", "+7"]
  numbers: [n for n: UInt32 in [r.number for r in rows]];  // [3, 4, 7]
  cells:   "a, b".split[","];                              // ["a", " b"]
  clean:   [c.trimmed for c in cells];                     // ["a", "b"]
  zero:    "x".number or 0;                                // 0
  ```
