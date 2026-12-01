# Texts with holes

`f"…"` and `t"…"`, first met in [Numbers, text and Bools](../getting-started/numbers-text-and-bools.md), as the library's `format`.

A format text with its values written in the holes reads better, as `f"…"` ([Basic syntax](../getting-started/basic-syntax.md)):

```graph
n:     3;
total: 12;
w:     6;
label: f"{n} of {total}";                                       // "3 of 12"
same:  (format: { text: "{} of {}", with: [n, total] }).value;  // the same text
cell:  f"[{n * 100 / total:>w$}%]";                             // "[    25%]"
```

`f"…"` is short for `(format: t"…").value`, and `t"…"` for the struct `format` is given:
`t"{n} of {total}"` is `{ text: "{} of {}", with: [n, total] }`. Nothing else is new, so
what is written, what is left for run time and what is refused are `format`'s.

- A hole is a value of the language, then its spec after the first `:` that is not inside
  brackets or a text. It holds the value, not a position: `{}` and `{0}` are refused.
- A width or precision may be a name with `$` (`{x:>w$}`): its value goes after the holes'
  values in `with`, and the spec says its position, as Rust's `format!` does.
- The names in a hole are those of the place the text is written: `f"{text}"` writes the
  `text` around it, not the field of the struct it is short for.
- A text with holes whose values are sets is in the set of texts its pieces write: its
  written pieces in turn, each hole the texts its value writes. `f"{points} points"` is a
  text ending in `" points"`, so it is never `""`, and a `match` arm for `""` is left nothing.
  When every hole is a set written there, or a known value, the text is that set itself:
  `f"{p}{Str}"` with `p` one text is the texts that begin with `p` (nothing in it waits for
  the program to run), so `true is (f"{p}{Str}" is Word)` asks whether some text beginning
  with `p` is a `Word`.
- Escapes are those of any text, and are read first. A text inside a hole has its quotes
  escaped: `f"{(join: { parts: xs, by: \", \" }).text}"`.

`t"…"` is for structs that keep the text and the values apart, as `Template` and `Html` do
([Templates](templates.md)). An `f"…"` gives a finished text, which such a struct would read as a format text
again, so a `{` in a value would break it; with `t"…"` a value is only ever a value, and `Html`
escapes a text in a hole as HTML asks. Python's
t-strings are the same idea.
