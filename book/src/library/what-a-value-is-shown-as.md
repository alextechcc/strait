# What a value is shown as

How a notebook shows the value of a cell.

A notebook shows the value of a cell. How is the value's own to say, with two fields:
`content_type`, a MIME type, and `value`, the text of that type. An `Html` is such a value:
its `content_type` is `"text/html"`, so it is shown as a page. Nothing else is special
about `Html`, and any struct with the two fields is shown the same way:

| Value | `content_type` | Shown as |
| --- | --- | --- |
| `Html` | `text/html` | a page |
| `Markdown: { value: f"**{n}** readings" }` | `text/markdown` | formatted text |
| `SvgImage: { value: … }` | `image/svg+xml` | a drawing |
| `{ ..line_plot, x: hours, y: km }` | `application/vnd.vegalite.v5+json` | a chart |
| anything else | | text: the view ([What a value already has](what-a-value-already-has.md)) |

A value is always shown as text too, so a notebook that cannot draw a type falls back to
the view. A value that merely holds an `Html`, such as a struct with a field `html`, is
shown as its view; ask for the field to see the page. An element or a component of the HTML
library is an `Html` ([HTML as values](../page/html-as-values.md)), so it is shown as a page, its `html`.

`Markdown`, `SvgImage` and the plots are in the notebook library
(`crates/graph-html/notebook.graph`), written in the language. A plot draws nothing: it is
data, a [Vega-Lite](https://vega.github.io/vega-lite/) spec as a struct, and its `value` is
that struct as JSON, which the library's `json` writes. The notebook's page does the
drawing.

```graph
hours: [0, 1, 2, 3];
km:    [0, 42, 95, 130];
trip:  { ..line_plot, x: hours, y: km, title: "Distance", x_title: "h", y_title: "km" };
```

`line_plot`, `bar_plot` and `scatter_plot` take two lists as long as each other, `x` and
`y`; `histogram` takes one, `values`, and counts how many fall in each of at most `bins`
ranges. Each has a title, the titles of its axes, a `width` and a `height`, with usual
values, so it is copied with `..` and the fields that differ are written ([Copying](../set-operations/copying.md)).
`trip.spec` is the chart as a struct, to read or to change: `{ ..trip.spec, mark: "area" }`.

## Written in full: `{:#?}`

The view `{:?}` writes a value on one line, shallow. `{:#?}` (the REPL's `:full`) writes all of
it, laid out for reading, the way the notebook's hover card prints a value:

- A struct breaks one field a line. Anything nested, and a list, stays on one line when it fits
  80 characters, and otherwise breaks the same way.
- Inside each struct the given fields come first, then the computed ones, each group in the
  order a walk of its `fields` gives (names that are numbers first, then alphabetical). Fields
  have no order of their own, so this is the same struct. A value's entries come after its
  fields, each written `self[key]: value`, in key order: `{ owner: "Ann", self["fig"]: 1,
  self["pear"]: 2 }`.
- A list of plain values (numbers, texts, Bools, tags) fills each line, in columns as wide as
  its widest member.
- A float keeps its suffix: `98.03f64` is a float, `98.03` an exact number.

```graph
Room:     { w: Int32, h: Int32, area: w * h };
kitchen:  Room: { w: 3, h: 4 };
full:     f"{kitchen:#?}";
cal:      [{ offset: 12, gain: 1.0021 }, { offset: -7, gain: 0.9987 }];
cal_full: f"{cal:#?}";
squares:  [n * n for n in 0..30];
sq_full:  f"{squares:#?}";
```

`full` is the text

```text
{
    h: 4,
    w: 3,
    area: 12,
}
```

`cal_full` fits on one line, so it stays on one:

```text
[{ gain: 1.0021, offset: 12 }, { gain: 0.9987, offset: -7 }]
```

and `sq_full` fills its lines:

```text
[
      0,   1,   4,   9,  16,  25,  36,  49,  64,  81, 100, 121, 144, 169, 196,
    225, 256, 289, 324, 361, 400, 441, 484, 529, 576, 625, 676, 729, 784, 841,
]
```

The card prints a value the same way, with its own width, the positions of a list's members in
a grey gutter, and one more shorthand: a value already printed on the card is written "same as"
where it was printed. `{:#?}` and the card's Copy write it out again: what they write is the
value, in full, as the language writes it.
