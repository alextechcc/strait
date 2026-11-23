# What a value is shown as

How a notebook shows the value of a cell.

A notebook shows the value of a cell. How is the value's own to say, with two fields:
`content_type`, a MIME type, and `value`, the text of that type. An `Html` is such a value:
its `content_type` is `"text/html"`, so it is shown as a page. Nothing else is special
about `Html`, and any struct with the two fields is shown the same way:

| Value | `content_type` | Shown as |
| --- | --- | --- |
| `Html` | `text/html` | a page |
| `Markdown & { value: f"**{n}** readings" }` | `text/markdown` | formatted text |
| `Svg & { value: … }` | `image/svg+xml` | a drawing |
| `{ ..line_plot, x: hours, y: km }` | `application/vnd.vegalite.v5+json` | a chart |
| anything else | | text: the view ([What a value already has](what-a-value-already-has.md)) |

A value is always shown as text too, so a notebook that cannot draw a type falls back to
the view. A value that merely holds an `Html`, such as a struct with a field `html`, is
shown as its view; ask for the field to see the page. An element or a component of the HTML
library is an `Html` ([HTML as values](../page/html-as-values.md)), so it is shown as a page, its `html`.

`Markdown`, `Svg` and the plots are in the notebook library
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
values, so it is copied with `..` and the fields that differ are written ([Narrowing, combining and copying](../names/README.md)).
`trip.spec` is the chart as a struct, to read or to change: `{ ..trip.spec, mark: "area" }`.
