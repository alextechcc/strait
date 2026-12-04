# Style

How a program is laid out, in the book and in the example files: one layout, written by a
formatter (`cargo graph fmt <file>…`, which also lays out the ```` ```graph ```` blocks of a
Markdown file; in the web REPL, a cell's **⋯ › Lay out the code**, or Alt+Shift+F). Layout
never changes what a program means: the parser reads no rule from spacing, and a comma before
a closing bracket is the same as none. The formatter only writes a text back when the two
read as the same program (the same tokens, the same syntax tree and the same comments), and
a test lays out every example and every block of this book that way.

## Names of sets

A set's name completes "x is …": `x is Int32`, `r is Range`, `t is Checked`, `e is Click`.
So a set is named with a noun (`Range`, `Token`, `Element`) or with an adjective or past
participle (`Checked`, `Stateful`, `Keyed`, `Shown`), never with a verb (`Check`,
`Memoize`) or a preposition alone. A field is named for what it holds (`valid_if`, `count`,
`rows`, `base`, `watched`), never with a word that only says it is what the struct is about
(`of`).

A set that values are made of, as a type is instantiated, is capitalized (`Room`, `Click`,
and the HTML library's elements and components: `Div`, `Li`, `H1`, `Btn`), and a value or a
field is not (`room`, `count`). This is a convention only: no rule of the language reads a
name's spelling, and an element's tag is its field `element`, never its name.

## Lines

- A line of code is at most 90 characters, its comment included.
- One statement to a line: never two statements side by side, even short ones.
- Indentation is four spaces for each level of brackets that stays open at the end of a line.
- A text is never broken to fit: a long `f"…"` stays on its line.
- Comments and the empty lines between statements (one at most) stay where they are
  written. A comment at the end of a line that would take it past 90 characters goes on a
  line of its own above it.

## Narrowing

- `:` has no space before it and one after, wherever it stands: in a statement, in a chain,
  in a pattern, in braces. `x: Int32: >= 0;`, `kitchen: Room: { w: 3, h: 4 };`,
  `(join: { parts: xs, by: ", " }).text`, `n: Int: > 5 => n`.
- A narrowed alternative of `|` is in parentheses, since `:` is looser than `|`:
  `(Int: >= 0) | Str`.
- A choice too long for its line goes on at the `|` that would pass the line's end, one
  level in:

  ```graph
  Message: NewTodo | Toggle | ToggleAll | StartEdit | SaveEdit | EditKey | Destroy
      | ShowOnly | ClearCompleted | SwitchTheme;
  ```

## Brackets

- What fits on its line stays on it: `Point: { x: Int32, y: Int32 };`,
  `room: { w: 3, h: 4, area: w * h };`.
- A struct, a list or a `match` that does not fit opens its bracket at the end of the line,
  puts each member on a line of its own, one level in, each with a comma after it, and
  closes the bracket alone at the indentation of the line that opened it:

  ```graph
  banner: Header: {
      show_user: UserProfile,
      current:   Str,
      inner:     ["Signed in as ", show_user: { user_id: current }],
  };
  ```

- A bracket that holds a single member ending in a bracket of its own is not opened on a
  line of its own: the inner bracket is, and the two close together:

  ```graph
  written: (join: {
      parts: [(html_part: { part: one, at: place }).html for one in many],
      by:    ", ",
  }).text;
  ```

- Parentheses opened over lines have no comma after their last member.

## Columns

- Members of a bracket, or statements, that stand one under the other on one line each, with
  no empty line or comment between them, have the values after their `name:` in one column,
  as long as every line still fits:

  ```graph
  answer:   42;
  greeting: "hello";
  ratio:    1 / 3;  // exact: one third, not 0.333…
  ```

- The comments at the ends of lines one under the other stand in one column too.

## Match

- A `match` of one or two arms that fits stays on one line:
  `match user { Missing => user_id, name => name }`. One of more arms has an arm a line,
  with `=>` in one column when the patterns are short:

  ```graph
  sign: {
      n: Int32,
      word: match n {
          0   => "zero",
          > 0 => "positive",
          _   => "negative",
      },
  };
  ```

- A pattern of a list too long for its line, with the start of its result, is opened like
  any list:

  ```graph
  value: match [left, right] {
      [
          a: Quantity: { unit: { offset: 0, scale: 1 } },
          b: Quantity: { unit: { offset: 0, scale: 1 } },
      ] => Quantity: { unit: a.unit, amount: a.amount * b.amount },
      _ => never,
  };
  ```

## Walks

- A walk that does not fit puts what it writes on one line and the `for` part on the next,
  both one level in:

  ```graph
  depths: [
      [0, ..[depths[read] + 1 for read in steps[at].reads]].max
      for at in 0..steps.len
  ];
  ```

## Not laid out by the formatter

- Prose: the comments of the example files are wrapped by hand, at about 90 characters.
- Rows of data are not put in columns past their first `:` (`metre:     { dims: …, scale: 1 }`
  and `kilometre: { dims: …, scale: 1000 }` have their values one under the other, not each
  field).
