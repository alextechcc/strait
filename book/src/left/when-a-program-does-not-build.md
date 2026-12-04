# When a program does not build

What the compiler says when what is left is empty.

A program that does not build is told what, where, why, and, when it can be seen, what to
write instead. Every error is told the same way, by `cargo graph lint`, by the REPL, by the
notebook and by `graph!` in Rust:

- **the headline**, one sentence: which name or value has no value, which set or rule it is
  not in (by name: the prelude's `Checked`, a struct's condition, `Int8`, a rule of the
  program), and the expression that decided it, written again with its values put in;
- **where**: the file, line and column, and the line with a caret under the place;
- **`because:`** the steps that led there, each on a line of its own: the field the emptiness
  started at, what a set of the library is;
- **`help:`** what to write instead, when there is something obvious.

A checked type whose `valid_if` works out to `false` ([Conditions](../set-operations/conditions.md))
names the definition that says it must be `true`, the condition, and the values that made it
false:

```graph
Span: Checked: { lo: Int32, hi: Int32, valid_if: lo <= hi };
t:    Span: { lo: 9, hi: 2 };
```

```text
error[E-NEVER]: `t` is not `Checked`: its `valid_if`, `lo <= hi`, is `9 <= 2`, which is false, but it needs to be in the set `true`
 --> shapes.graph:2:1
  |
2 | t:    Span: { lo: 9, hi: 2 };
  | ^
  = because: `Checked` (prelude) says `valid_if` is in the set `true`
```

A condition is told the same way: `used <= limit: true`, with `used` 12 and `limit` 10, gives
``the condition `used <= limit: true` does not hold: `used <= limit` is `12 <= 10`, which is
false, but it needs to be in the set `true` ``. One that narrows a name through a path
([Conditions](../set-operations/conditions.md)) and leaves nothing of the field is told with
the field's value: `r.area: 13`, with `r`'s area 12, gives ``the condition `r.area: 13` does
not hold: `r.area` is `12`, but it needs to be in the set `13` ``. A condition at the top of
a file that neither narrows nor can be seen to hold (`b + 1: 10` with `b` an `Int32`) gives
``the compiler cannot see that the condition `b + 1: 10` holds``.

An empty value names what left it empty: the statements about a name that have nothing in
common, each with its line, or a value and the set it is not in; the two sides of a `:`; the
pair no side's operator has a value for ([Operators](../operators/README.md)); a division by
zero. A set of the library is said with its statement, since that is where its bounds are
written:

```graph
a: Int8;
a: 300;
```

```text
error[E-NEVER]: `a` has no value: `300` (line 2) is not in `Int8` (line 1)
 --> sizes.graph:1:1
  |
1 | a: Int8;
  | ^
  = because: `Int8` is `Int: Within: { lo: -128, hi: 127 }` (prelude)
```

A struct given a field on the right of `:` is checked against what the left says of it, at
the field ([Combining](../set-operations/combining.md)). The right side only narrows: a value
outside the left's set, or a set wider than it, is refused there, with the two sets:

```graph
Room: { w: Int32, h: Int32, area: w * h };
k:    Room: { w: "wide", h: 4 };
```

```text
error[E-NARROW]: `Room` says `w` is `Int32`, and `"wide"` is not in it: `:` narrows what is on its left, and nothing would be left
 --> rooms.graph:2:15
  |
2 | k:    Room: { w: "wide", h: 4 };
  |               ^^^^^^^^^
  = because: `Room: { … }` refines `Room`: what is on the right may only narrow `w`
```

Statements about one name in pieces are not a `:`: none refines another, and what they leave
empty is told as an empty value. In a struct, the field named is the one the emptiness starts
at, not a field computed from it; the fields it emptied on the way are a step of why:

```graph
Room: { w: Int32, h: Int32, area: w * h };
k:    Room;
k:    { w: "wide", h: 4 };
```

```text
error[E-NEVER]: `k.w` has no value: `"wide"` (line 3) is not in `Int32` (line 1)
 --> rooms.graph:2:1
  |
2 | k:    Room;
  | ^
  = because: `k.area` has no value because `k.w` has none
  = because: `Int32` is `Int: Within: { lo: -2147483648, hi: 2147483647 }` (prelude)
```

An operator whose table has no rule for a text, a Bool, an id or a list names the operator and
the value, and says how the same operation is written here:

```text
error[E-NO-FIELD]: `+` cannot work on `"a"`, a text: no rule of `operators.add` is about it
 --> sum.graph:1:4
  |
1 | v: "a" + "b";
  |    ^^^^^^^^^
  = because: `+` reads the member of `operators.add` at its two sides, and a rule must be about every pair they may be (section 9)
  = help: texts are put together in a text with holes, `f"{a}{b}"`, or with the library's `join` (section 10)
```

A name or a field nothing defines is answered with the one it is a slip of (``help: did you
mean `width`?``), or with what the same idea is called here when the word is another
language's: `xs.length` is `xs.len`, `null` is a set with the id `None` in it, `if` is a
`match`, and `a = 3` is `a: 3`.

Brackets read a value's entries, and `.` its fields; the two never meet ([Members at a
key](../data/members-at-a-key.md)). Brackets or a walk over a value that has no entries is told
with `E-NO-ENTRIES`, and the help names the field read or the walk that was likely meant:

```graph
point: { x: 3, y: 4 };
a:     point["x"];
```

```text
error[E-NO-ENTRIES]: brackets read a value's entries, and this struct has none
 --> shapes.graph:2:8
  |
2 | a:     point["x"];
  |        ^^^^^^^^^^
  = because: a struct has only the entries it writes, with `name[k …]: v` or `self[…]: v`; its fields are not entries
  = help: read the field with `.`: `point.x`
```

A walk of such a struct, `[k for [k, _] in point]`, is told ``error[E-NO-ENTRIES]: `for` walks
a value's entries, and this struct has none``, with ``help: walk its fields with `.fields`:
`for [k, v] in s.fields` ``; a list read at a text, `xs["len"]`, ``error[E-NO-ENTRIES]: a
list's entries are at its positions, and `"len"` is no position``, with ``help: read the field
with `.`: `xs.len` ``. A walk of a rule over a set of keys, `[k for [k, _] in double]` with
`double[n: Int]: n * 2`, is ``error[E-WALK]: `for` walks a value's entries, and a rule over a
set of keys lists none of them``: walk a list of the keys wanted, and read each. And `fields`
in braces written as anything but entries is ``error[E-FIELDS]: `fields` in braces says what
the braces' fields are, as entries keyed by their names``, with ``help: write `fields[k: S]:
T` for a rule over field names, or `fields[k for …]: v` for fields written by a walk``.

## Warnings

A warning does not stop a program building: it points at something that is most likely a
mistake. `cargo graph lint` and `graph!` print them after the errors, in the same form, with
`warning` in place of `error`; the REPL and the notebook tell a line's warnings under it
(`warning W-UNUSED: …`). Each has an id, by which a comment can silence it
([below](#silencing-a-warning)):

| Id | Warns about | Told in |
| --- | --- | --- |
| `W-ARM-NEVER` | an arm of a `match` that the arms above it always take first | [Match](../match/README.md) |
| `W-COPY-HIDES` | a field copied with `..x` that hides a name outside the braces | below |
| `W-FLOAT-ORDER` | a sum of floats a struct that says `build.parallel: Parallel` works out at once | [What the compiler makes](../rust/what-the-compiler-makes.md#how-a-definition-is-made-build) |
| `W-KEEPS-ALL` | a walk of the whole of a list that grows as the program runs: every member is kept | [Step by step](../state/machines.md#what-is-kept) |
| `W-PATTERN-NEW-NAME` | a pattern that makes a new name one slip from a name in scope | [Taking apart](../data/taking-apart.md) |
| `W-PATTERN-READS` | a name in a pattern that is read, where a new name may have been meant | [Taking apart](../data/taking-apart.md) |
| `W-RANGE-MEMBER` | `[e..]` in a pattern, one member in a range, where `[e, ..]` may have been meant | below |
| `W-READS-ITSELF` | a field that reads itself | below |
| `W-RUST-NAME` | a Rust item named otherwise than its name in the program, since that name is taken | the Rust `graph!` writes |
| `W-SILENCE-UNUSED` | a `// silence:` comment that silences nothing | [below](#silencing-a-warning) |
| `W-TUNING-MEANING` | a statement of the program's tuning file that narrows something other than a setting (`build`) | [A tuning file](../rust/what-the-compiler-makes.md#a-tuning-file) |
| `W-UNUSED` | a field added with `:` that nothing reads | below |
| `W-VALUE-READ` | a definition narrowed in place with its inputs and read for its `value`, where a rule read at its inputs is meant | [Members at a key](../data/members-at-a-key.md) |

**A field added that nothing reads** (`W-UNUSED`). A field added on the right of `:` to a
struct of the program (`k: Room: { … }`, where `Room` has no field of that name) that
nothing reads is most likely a slip: it is the one the direction of `:` cannot refuse,
since a struct may always be given more fields, so a misspelt field is a new one. The
warning names the nearest field of the left that the braces do not give:

```graph
Room: { w: Int32, h: Int32, area: w * h };
k:    Room: { widht: 3, h: 4 };
Size: { extra: Int32, total: k.h + extra };
Size.build.visible: true;
```

```text
warning[W-UNUSED]: `widht` is added to `Room`, and nothing reads it
 --> rooms.graph:2:15
  |
2 | k:    Room: { widht: 3, h: 4 };
  |               ^^^^^
  = because: `Room` has no field `widht`, so `:` adds one
  = help: did you mean `w`?
```

What counts as read is what the program reads, as the compiler works it out: a name used, a
field read with `.`, by its name inside braces, by a pattern, by a walk (`for [k, v] in s.fields`),
by a test against a struct set, and whatever a name Rust sees holds (Rust reads it). Nothing
is decided from how a name is spelt. It is measured in a program that Rust sees something of,
from what it sees. Not measured, and so never warned about: a file Rust sees nothing of (a
notebook, the REPL, a file to include: each of its names is there to be asked about), a
top-level name (every file is also a notebook, whose names are shown or asked about), the
files a program includes and the prelude, the names a pattern makes and does not use, the
fields of a struct that are not added with `:` (a value handed to Rust or to the page is
read where the compiler does not see it), and a field added to a struct of an included file
or of the library (an element walks the attributes it is given, and the page's runtime
reads a component's `key`).

**A field that reads itself** (`W-READS-ITSELF`). Inside braces a name finds the nearest field
of its spelling, the one being written included ([Where a name is looked for](../names/where-a-name-is-looked-for.md)),
so `editing: editing == n` reads the field it writes, not the `editing` outside the braces.
When a name of that spelling is outside, the warning says so: `^editing` is the outer one.
The same reading, with no warning, finds a field of what the braces narrow, or the field of
braces further out being written: in `(join: { parts: [c for c in text.chars], by: "" })`,
`text` is `join`'s own `text`, worked out from `parts`, and in `text: (replace: { text, … })`
the `{ text }` is the `text` being written. Each needs itself and has no value; the error
names the name that did (`^^text` is the `text` two out).

**A copied field that hides an outer name** (`W-COPY-HIDES`). The fields `..x` copies are
names in its braces ([Copying](../set-operations/copying.md)). One read beside the copy, where
a name of the same spelling is outside the braces and is not the same field, is warned
about: in `{ ..order, count: total + 1 }`, `total` is `order.total`, not the `total` outside
the braces. Writing `order.total` (or `^total`) says which.

**One member in a range, where any rest was meant** (`W-RANGE-MEMBER`). `..` straight after
a member is a range, so the pattern `[low..]` is a list of one member, at least `low`, not
`low` and the rest of the list, which is `[low, ..]` ([Lists](../data/lists.md#any-rest)).
The warning gives the comma; `[_: low..]` says one member in the range, and is not warned
about. Where the name before `..` is not defined, the error it gives says the same.

```graph
low: 3;
x:   match [5, 9] { [low..] => 1, _ => 0 };
```

```text
warning[W-RANGE-MEMBER]: `low..` here is one member, in the range from `low` up, not `low` and the rest of the list
 --> lists.graph:2:22
  |
2 | x:   match [5, 9] { [low..] => 1, _ => 0 };
  |                      ^^^^^
  = because: `..` straight after a member is a range: `[e..]` is a list of one member, at least `e`
  = help: for the first member and any rest, write a comma: `low, ..`; for one member in the range, `_: low..`
```

**Where an error is met in another file.** An error met while working out a struct of the
library or of an included file is told at the program's innermost place that led there, and
says where it was met as a step of why (``because: met at line 845 of the included file
`html`, while working this out``).

## Silencing a warning

A warning is most likely a mistake, not always one. Where what it points at is meant, a
comment at the end of the line says so, and the warning is not given:

```graph
low: 3;
x:   match [5, 9] { [low..] => 1, _ => 0 };  // silence: W-RANGE-MEMBER
```

`// silence:` is followed by one id or more, parted by commas
(`// silence: W-UNUSED, W-PATTERN-READS`); after the last id and a space, anything may
follow, for the reader (`// silence: W-RANGE-MEMBER one member, at least 3`). It silences
those warnings on the line it ends, and only there: a warning is on the line its place starts
at, the line its `-->` names. It works the same wherever a program is compiled:
`cargo graph lint`, the REPL, the notebook, and the files a program includes.

**This is the one comment that means something to the compiler.** Every other comment changes
nothing, and a doc comment (`///`) only says what a statement is for
([Doc comments](../getting-started/doc-comments.md)). A `// silence:` comment changes no
value either: it only says which warnings are not told.

A comment that silences nothing is itself warned about (`W-SILENCE-UNUSED`), so that one
left behind when the code it was about changed, or one with a misspelt id, is found: an id
that is not given on its line, an id that is no warning (with the one it is a slip of), an
error's id (an error cannot be silenced: a program with one does not build), a comment that
names no id, and one on a line of its own, which ends no line of code.

```graph
x: match [5, 9] { [n, ..] => n, _ => 0 };  // silence: W-RANGE-MEMBER
```

```text
warning[W-SILENCE-UNUSED]: `W-RANGE-MEMBER` is not given on this line, so silencing it here does nothing
 --> lists.graph:1:41
  |
1 | x: match [5, 9] { [n, ..] => n, _ => 0 };  // silence: W-RANGE-MEMBER
  |                                         ^
  = help: take `W-RANGE-MEMBER` out of the comment, or move the comment to the line the warning points at
```
