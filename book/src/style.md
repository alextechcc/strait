# Style

How a program is laid out, in the book and in the example files: one layout, so that a
formatter can follow it later. Layout never changes what a program means: the parser reads
no rule from spacing, and a comma before a closing bracket is the same as none.

## Lines

- A line of code is at most 90 characters, its comment included.
- One statement to a line: never two statements side by side, even short ones.
- Indentation is four spaces for each level of brackets that stays open at the end of a line.
- A text is never broken to fit: a long `t"…"` or `f"…"` stays on its line.

## Narrowing

- `:` has no space before it and one after, wherever it stands: in a statement, in a chain,
  in a pattern, in braces. `x: Int32: >= 0;`, `kitchen: Room: { w: 3, h: 4 };`,
  `(join: { parts: xs, by: ", " }).text`, `n: Int: > 5 => n`.
- A chain broken over lines ends each line with its `:`, the next narrower one level in:

  ```graph
  long_name: Quantity:
      { unit: kilometre, amount: 12.5 };
  ```

- A narrowed alternative of `|` is in parentheses, since `:` is looser than `|`:
  `(Int: >= 0) | Str`.

## Structs

- A struct that fits on one line, and has only given fields (a type, or a row of data),
  stays on one line: `Point: { x: Int32, y: Int32 };`.
- Rows of the same shape stand one under the other, their columns aligned:

  ```graph
  metre:     { dims: length_dims,      scale: 1,    offset: 0,      short_name: "m" };
  kilometre: { dims: length_dims,      scale: 1000, offset: 0,      short_name: "km" };
  ```

- Otherwise, as soon as a struct has a computed field, a `match`, a nested element, or more
  than about three fields that do not fit, each field goes on a line of its own, with a
  comma after it, and the closing `};` on a line of its own at the indentation the struct
  started at. Its given fields, the ones whoever uses it gives, may stay together on the
  opening line, so that the line says what it waits for:

  ```graph
  sign: { n: Int32,
      word: match n {
          0   => "zero",
          > 0 => "positive",
          _   => "negative",
      },
  };
  ```

- Field values are aligned in a column when the fields are a list of the same kind of thing
  (`given`, `computed`, the parts of a unit); otherwise one space after the `:`.
- A copy that changes several fields keeps `..name` on the opening line:
  `{ ..card,` and then a field a line.

## Elements

An element tree is laid out like the HTML it writes:

- An element with children opens its `body: [` on its own opening line, puts one child on
  each line, one level in, and closes with `]` at the indentation of the line that opened
  it, then the element's ` }`.
- A short element with no children, or with one short child, stays on one line:
  `span: { class, body: shown }`.
- A single element that is a `body` on its own (not a list) goes on the next line,
  one level in: `p: { class: "lead", body:` and then `h1: { … },`.
- A field that holds a tree of elements starts it on its own line, the tree's lines one
  level in.

```graph
banner: Component: { show_user: UserProfile, current: Str,
    view: header: { body: [
        "Signed in as ",
        show_user: { user_id: current },
    ] },
};

view: main: { body: [
    top,
    div: { class: "body", body: [side, talk] },
] };
```

## Lists and walks

- A list that fits stays on one line. One that does not opens `[` at the end of a line,
  puts its members a line each (or, for a set written with `in`, as many short members to
  a line as fit), and closes `]` alone.
- A walk that does not fit puts what it writes on one line and the `for` part on the next,
  both one level in:

  ```graph
  rows: [
      [0, ..[rows[read] + 1 for read in steps[at].reads]].max
      for at in 0..steps.len
  ],
  ```

## Match

- Each arm is on a line of its own, with `=>` aligned when the patterns are short. A `match`
  whose arms are all short may stay on one line:
  `match user { Missing => user_id, name => name }`.
- An arm whose result does not fit after `=>` opens the result's brackets at the end of the
  line and lays the result out below, one level in.
- A long pattern of a list is broken after a comma, the next member under the first:

  ```graph
  [a: Quantity: { unit: { offset: 0 } },
   b: Quantity: { unit: { offset: 0 } }] => Quantity: {
  ```

## Library structs given several fields

A library struct given several long fields, such as `join` or `format`, puts each field on
a line, and closes with `}).text` (or whichever field is read):

```graph
written: (join: {
    parts: [(html_part: { of: one }).html for one in many],
    by:    "",
}).text,
```

## Not laid out yet

- TODO: `crates/graph-web/examples/page_notebook.graph` was being changed by other work when
  this layout was applied, and still has its old one.
- The comments of the example files are wrapped at about 95 characters, not 90.
