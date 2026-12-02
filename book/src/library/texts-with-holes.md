# Texts with holes

`f"…"`, first met in [Numbers, text and Bools](../getting-started/numbers-text-and-bools.md), is the library's `Template`.

A format text with its values written in the holes reads better, as `f"…"` ([Basic syntax](../getting-started/basic-syntax.md)):

```graph
n:     3;
total: 12;
w:     6;
label: f"{n} of {total}";                                       // "3 of 12"
same:  (format: { text: "{} of {}", with: [n, total] }).value;  // the same text
cell:  f"[{n * 100 / total:>w$}%]";                             // "[    25%]"
```

`f"…"` is short for the library's `Template` given its parts: `f"{n} of {total}"` is
`Template: { template: "{} of {}", values: [n, total] }`. `template` is the text with a `{}`
for each hole, `values` what fills them, and `value` the finished text, which `format` also
writes. Nothing else is new, so what is written, what is left for run time and what is
refused are `format`'s.

**A template is a text.** Where a text is wanted it is its `value`: in a set of texts
(`label: Str: f"…"`, a `match` arm `"3 of 12" =>`, `f"…" is Word`, a member of `[Str; _]`),
compared (`f"{n}" == "3"`), read for a text's field (`f"{n} of {total}".len`), written in
another text's hole, shown, and given to Rust. So an `f"…"` read only as a text is that text,
and Rust is given a `String` made with `format!`. Its own fields are there too:
`f"{n} of {total}".template` is `"{} of {}"` and `.values` is `[3, 12]`.

- A hole is a value of the language, then its spec after the first `:` that is not inside
  brackets or a text. It holds the value, not a position: `{}` and `{0}` are refused.
- A width or precision may be a name with `$` (`{x:>w$}`): its value goes after the holes'
  values in `values`, and the spec says its position, as Rust's `format!` does.
- The names in a hole are those of the place the text is written: `f"{values}"` writes the
  `values` around it, not the field of the struct it is short for.
- A text with holes whose values are sets is in the set of texts its pieces write: its
  written pieces in turn, each hole the texts its value writes. `f"{points} points"` is a
  text ending in `" points"`, so it is never `""`, and a `match` arm for `""` is left nothing.
  When every hole is a set written there, or a known value, the text is that set itself:
  `f"{p}{Str}"` with `p` one text is the texts that begin with `p` (nothing in it waits for
  the program to run), so `true is (f"{p}{Str}" is Word)` asks whether some text beginning
  with `p` is a `Word`.
- Escapes are those of any text, and are read first. A text inside a hole has its quotes
  escaped: `f"{(join: { parts: xs, by: \", \" }).text}"`.

A struct that wants the text and the values apart reads `template` and `values`: `Html`
([Templates](templates.md)) fills each hole as HTML asks, so `Html: f"<p>{name}</p>"` escapes
the text `name` and puts an `Html` in as it is. A finished text read again as a format text
would break on a `{` in a value; the parts never are. Python's t-strings keep their parts the
same way, though there the finished text is a separate step; here a template is its text
wherever a text is wanted.
