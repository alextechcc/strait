# What needs more than one value

The library's structs. `line` is from [What a value already has](what-a-value-already-has.md).

These are structs with computed fields, combined with what you give like any struct of
yours. What you give and what you read are all of their fields: a library struct that
combines with itself passes its own fields on with `^` and `{ name }` ([Where a name is looked for](../names/where-a-name-is-looked-for.md)), as
`join: { parts: [q, ..more], by }` does, so it has no field that only gives a value a
second name.

| Struct | You give | You read |
| --- | --- | --- |
| `wrap`, `saturate` | `n`, `into` (one of `Int8` … `UInt64`) | `value`: `n` brought into `into` |
| `split` | `text`, `by` | `parts` |
| `join` | `parts`, `by` | `text` |
| `replace` | `text`, `this`, `with` | `text_after` |
| `starts_with`, `ends_with`, `contains` | `text`, `this` | `value`: whether `text` begins with `this`, ends with it, has it anywhere in it |
| `format` | `text`, `with` (a list) | `value` |
| `same` | `a`, `b` | `value`: whether they are the same, data field by data field |
| `zip` | `left`, `right` (lists) | `value`: `[[x, y], …]`, the members side by side, as long as the shorter |
| `data` | `of` (a struct) | `value`: the `[name, value]` pairs of `of` that are data |
| `EqualByFields` | nothing: a struct is narrowed by it, `P: EqualByFields: { x: Int32 }` | `eq`, so `==`, that compares the data fields one by one, in the order a `for` walks them |
| `OrderedByFields` | nothing, as `EqualByFields` | `eq` and `cmp`, so `==` and `<`, that compare the data fields the same way |
| `Equatable` | nothing: it is the set to narrow by where `==` is wanted | `eq`, however it works |
| `get` | `from` (a struct), `at` (a field name) | `value`: that field, or the tag `Missing` |
| `OrderedMap` | `pairs`, a list of `[key, value]` | `keys` and `values` in the order of the pairs, and `at`, the value of each key ([Values by key, in order](values-by-key-in-order.md)) |

```graph
sum32: (wrap: { n: 2000000000 + 2000000000, into: Int32 }).value;
words: (split: { text: line.trim, by: " " }).parts;  // ["two", "words"]
label: (format: { text: "{} of {:?}", with: [2, "three"] }).value;
rust:  (ends_with: { text: "main.rs", this: ".rs" }).value;  // true
```

`starts_with`, `ends_with` and `contains` follow Rust's methods of those names: the empty text
is at the start, at the end and inside of every text. Like `split` and `replace`, they are
written in the language. A text known to be of a shape is a regex ([Basic syntax](../getting-started/basic-syntax.md)):
`name is r".*\.rs"` asks the same as `ends_with` does of a `this` written out, and is a set as
well, so it can stand in a `match` arm. The three structs are for a `this` that is a value.

`format` follows Rust's `format!`: `{}` reads a value's `display` and `{:?}` its `repr`, so a
value without the field cannot be written that way. `{1}` writes the member at that
position. After a `:` comes Rust's spec, `[[fill]align][+][#][0][width][.precision][kind]`:

| Spec | Writes |
| --- | --- |
| `{:>8}` `{:*^9}` `{:<5}` | at least that many characters, aligned right, centred, left, filled with spaces or the character before the alignment |
| `{:+}` | a `+` before a number that is not negative |
| `{:05}` `{:+05}` | a number padded with zeros after its sign: `+0042` |
| `{:.2}` | a number with two digits after the point, or the first two characters of a text |
| `{:x}` `{:X}` `{:o}` `{:b}` | a whole number in base 16, 8 or 2; with `#`, after `0x`, `0o` or `0b` |
| `{:e}` `{:E}` | a number with an exponent: `1.5e3` |
| `{:?}` `{:#?}` | the `repr`; with `#`, the whole view ([What a value already has](what-a-value-already-has.md)) |
| `{:1$}` `{:.2$}` `{:.*}` | a width or precision that is a member of `with`: at that position, or the next one |

There is no `map`, `filter` or `fold`. They are `for` ([Walking with for](../for/README.md)) and a list that
mentions itself ([Sets, and names that mention themselves](../sets-and-self/README.md)).
