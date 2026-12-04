# What a notebook cell shows: the hand-off

For whoever builds the web notebook (`crates/graph-web`). It says what the language side
gives (built on the branch `html-components`), and what the notebook has to do with it.
Nothing in `crates/graph-web` was changed.

The model is Jupyter's: a cell's value is shown as a **bundle** of the same thing in several
MIME types, and the page draws the richest one it can.

## 1. From a value to a bundle

One rule, and it is the value's own to say (book section 10, "What a value is shown as"):

> A value that is a struct with a field `content_type`, a known text, and a field `value`, a
> text, is shown as that MIME type. Every value is also shown as `text/plain`.

```json
{
  "text/plain": "<the view, as the REPL writes it>",
  "<value.content_type>": "<value.value>"
}
```

- `text/plain` is always there. It is the view the REPL answers with (book section 10:
  shallow, bounded to about 160 characters; `BookProgram::view`). A cell whose value is not
  known yet has only this, with what is left written as source.
- The second entry is there when the two fields are. Read them with the evaluator like any
  field (`cell_value.content_type`, `cell_value.value`); when either is missing, not a
  text, or not known yet, there is no second entry.
- Nothing else is looked at. A struct that merely holds an `Html` in a field `html` is shown
  as its view (the book says so already); the user asks for the field.

Today the notebook finds an `Html` by asking whether the value is in the library's `Html`
(`template_preview` in `graph-compiler/src/book/view.rs`). That is the same rule for one
type: `Html` is `Template & { content_type: "text/html" }`. Reading `content_type` instead
makes `Markdown`, `SvgImage` and plots work with no code for each. A plain `Template` (no
`content_type`) keeps what it has today: its finished text, shown as text.

### The types

| `content_type` | Made by | `value` is | The page shows it as |
| --- | --- | --- | --- |
| `text/html` | `Html & t"…"`; `(render & { of: element }).html`; `{ ..document, … }.html` | an HTML fragment (or a whole document, from `document`) | a page, in a sandboxed frame (section 3) |
| `text/markdown` | `Markdown & { value: f"…" }` | Markdown (CommonMark) | formatted text |
| `image/svg+xml` | `SvgImage: { value: … }` | one `<svg>` element | an image: `<img src="data:image/svg+xml;utf8,…">` (so no script in it runs) |
| `application/vnd.vegalite.v5+json` | `{ ..line_plot, … }`, `bar_plot`, `scatter_plot`, `histogram`; anything with `Plot`'s fields | a Vega-Lite 5 spec, as JSON **text** | a chart (section 4) |
| any other | a struct of the user's with the two fields | that type's text | not drawn: the `text/plain` entry is shown, with the type named beside it |

The exact strings: `text/plain`, `text/html`, `text/markdown`, `image/svg+xml`,
`application/vnd.vegalite.v5+json`. They are the ones Jupyter front ends use, so a cell's
bundle can be written into an `.ipynb` output (`output_type: "execute_result"`, `data: {…}`)
unchanged, with one difference to mind: Jupyter keeps the Vega-Lite entry as a JSON object,
and here `value` is the JSON as a text. Parse it before writing an `.ipynb`.

`Markdown`, `SvgImage`, `Plot`, the plots and `json` are in `crates/graph-html/notebook.graph`;
the elements, the components and `document` in `crates/graph-html/html.graph`. A notebook
should make both includable, as it does `html.graph` today (`FILES` in
`graph-web/src/lib.rs`): `crates/graph-html/notebook.graph` is new and has to be added.

### An element is not a page until it is rendered

`p & { body: "hi" }` is a struct and is shown as one. `(render & { of: it }).html` is the
page. This is on purpose (one rule, no list of types the notebook knows), and it is open
question 65 whether the notebook should offer the page for a value that is an element.
Until that is decided: show the struct.

## 2. What the notebook must serve

All of it is vendored in `crates/graph-html/vendor` and reachable from Rust as
`graph_html::assets` (`assets::get("vega.min.js")` gives the bytes and the content type).
Nothing may be fetched from a CDN. Versions, sources, licences and checksums:
`crates/graph-html/vendor/VENDOR.md`, `SHA256SUMS`, `licences/`.

| File | Version | Needed for | sha256 |
| --- | --- | --- | --- |
| `daisyui.css` | daisyUI 5.7.50 | `text/html` (inside the frame) | `6a2cf91a0e9a7da09cf8109c45c3fae171e8967122576043f2b94da47fdf6b64` |
| `tailwind-browser.js` | @tailwindcss/browser 4.3.5 | `text/html` (inside the frame) | `2d0753619d37bb4452761b874ffc6ae6429e9e051eb26f44c5ac83c7362fc7b1` |
| `idiomorph.min.js` | idiomorph 0.8.0 | `text/html` (inside the frame; section 3) | `4cbd535caf7663a51eda9bce6595371c384fc430d54b8d414e29a61167f19f96` |
| `graph-patch.js` | this repository | `text/html` (inside the frame; section 3) | in `SHA256SUMS` |
| `vega.min.js` | Vega 5.33.1 | plots | `463f3db6a40b20e9747b4ed38f37ed0add508838f9141b1cf8366784b07b30c8` |
| `vega-lite.min.js` | Vega-Lite 5.23.0 | plots | `58c27358e26f2d319cf62f45bc17a4c8362f08645001df2ec8d341eee4097c7f` |
| `vega-embed.min.js` | vega-embed 6.29.0 | plots | `12d02acfbe3ec59ef9a37dd4822a2e04e2961b5bbb671bbe661d2221715b99da` |
| `htmx.min.js`, `idiomorph-ext.min.js` | htmx 2.0.11 | only a page that is its own application (`document` with `htmx: true`); a notebook cell does not need them | in `SHA256SUMS` |

Load the three Vega files in this order: `vega`, `vega-lite`, `vega-embed`. They are about
830 kB together; load them when the first plot is shown, not with the page.

A Markdown renderer is **not** vendored: none was asked for, and choosing one is the
notebook's. Until there is one, show `text/markdown` as preformatted text. Whatever is
chosen must not pass raw HTML through (or must put the result in the same sandboxed frame
as `text/html`).

## 3. `text/html`: a sandboxed frame, patched in place

### The frame

The HTML is the user's program's, and may hold anything a program can write, scripts
included. It must not reach the notebook's own page, its cookies or its API.

```html
<iframe sandbox="allow-scripts allow-forms" srcdoc="…"></iframe>
```

- `sandbox` **without** `allow-same-origin`: the frame has an opaque origin, so it cannot
  read the notebook's cookies or storage or call its API with the user's session. Do not add
  `allow-same-origin` together with `allow-scripts`: a frame with both can remove its own
  sandbox. `allow-forms` lets form controls work; no `allow-top-navigation`, no
  `allow-popups`.
- `srcdoc`, one document per cell, made by the notebook around the cell's fragment:

  ```html
  <!doctype html><html data-theme="light"><head><meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy"
        content="default-src 'none'; style-src ASSETS 'unsafe-inline'; script-src ASSETS 'unsafe-inline'; img-src data: ASSETS; font-src ASSETS">
  <link rel="stylesheet" href="ASSETS/daisyui.css">
  <script src="ASSETS/tailwind-browser.js"></script>
  <script src="ASSETS/idiomorph.min.js"></script>
  <script src="ASSETS/graph-patch.js"></script>
  </head><body><div id="cell">FRAGMENT</div>
  <script>/* the bridge, below */</script></body></html>
  ```

  `ASSETS` is the absolute URL the notebook serves the vendored files at (a `srcdoc` frame
  has no base URL of its own; an opaque origin can still load them, so they must be served
  without credentials and may be cached). The policy keeps a cell's page from loading or
  calling anything else: no network but the vendored files. `'unsafe-inline'` is there
  because Tailwind's browser build writes a `<style>` and a program may write inline
  scripts; it is acceptable only because the frame is sandboxed.
- When the value is already a whole document (it starts with `<!doctype html>`, as
  `document`'s does), use it as the `srcdoc` and rewrite nothing but its `/assets/` URLs to
  `ASSETS/`, or tell users to give `document` the notebook's path: `{ ..document, assets:
  "ASSETS", htmx: false }`.
- Height: the frame cannot be measured from outside. The bridge posts its height to the
  parent (`postMessage`), and the parent sets the frame's height.

### Patching, not replacing

When a cell's value is worked out again (an input changed), **do not set `srcdoc` again**:
that reloads the frame, the page flickers, and whatever was typed, focused or scrolled is
lost. The parent posts the new HTML to the frame, and the frame changes itself in place:

```js
// in the frame (the bridge)
addEventListener("message", (e) => {
  if (e.source !== parent) return;
  const m = e.data;                       // { html } or { ops }
  const cell = document.getElementById("cell");
  if (m.ops) GraphPatch.apply(cell.firstElementChild, m.ops);
  else if (m.html != null) Idiomorph.morph(cell, m.html, { morphStyle: "innerHTML" });
  parent.postMessage({ height: document.documentElement.scrollHeight }, "*");
});
// events of form controls go the other way (what the notebook has today for `name="page.x"`)
addEventListener("input", (e) => {
  if (e.target.name) parent.postMessage({ input: e.target.name, value: e.target.value }, "*");
});
```

```js
// in the notebook's page
frame.contentWindow.postMessage({ html: bundle["text/html"] }, "*");   // the frame's origin is opaque
addEventListener("message", (e) => { if (e.source === frame.contentWindow) { /* height, input */ } });
```

- **Morphing** (`{ html }`) is what the notebook can always do, since it has the new text:
  idiomorph changes the page that is there into the new one. An element with an `id` that is
  in both is the same element: it is kept, and moved if its place changed. So a program
  whose elements have `id`s keeps its inputs' carets and its lists' rows across updates; one
  without is matched by shape, which is right most of the time and loses the caret when a
  list changes order.
- **Ops** (`{ ops }`) are exact and cheaper, and are possible when the notebook has the
  cell's value as nodes before and after: `(render & { of: element }).nodes`, compared with
  `graph_html::patch::diff` (it reads any type that implements `AsNode`; implementing it for
  the evaluator's node view, `HtmlNode` plus a key, is about fifteen lines). The op format
  is section 5. This is an improvement to make after morphing works, not a requirement:
  with morphing alone there is no flicker and focus is kept.
- If applying ops throws (the frame's page is not the one the notebook thinks it is), post
  `{ html }` instead; that always converges.
- A cell whose value stops being `text/html` (an error, another type) replaces the frame.

The identity rule the language documents (book section 15, "Changing the page in place"):
an element is known by its `key`, else its `id`, else its place. `key` exists only in the
nodes, so it helps ops; morphing sees `id`s. Tell users: give `id`s to rows and inputs that
must persist.

## 4. Plots: `application/vnd.vegalite.v5+json`

```js
const spec = JSON.parse(bundle["application/vnd.vegalite.v5+json"]);
vegaEmbed(container, spec, { mode: "vega-lite", actions: false, renderer: "svg" });
```

- `mode: "vega-lite"` is required: the specs carry no `$schema` (a field cannot be named
  `$schema` in the language; the MIME type says the version).
- A plot is data, so it can be drawn in the notebook's own page: no frame is needed. Vega
  evaluates expression strings from a spec in its own interpreter, not with `eval`; the
  library's plots have none. A spec a user wrote by hand could load a URL
  (`data: { url }`): pass vega-embed a loader that refuses (`loader: { load: () =>
  Promise.reject(…) }`), or keep the notebook's Content-Security-Policy at
  `connect-src 'self'`.
- When the value changes, call `vegaEmbed` again on the same container (it replaces the
  chart), or keep the returned `view` and swap its data; either is fine at these sizes.
- The spec the library writes, for `{ ..line_plot, x: [0, 1, 2], y: [0, 1, 4], title:
  "Squares" }`:

  ```json
  {"data":{"values":[{"x":0,"y":0},{"x":1,"y":1},{"x":2,"y":4}]},
   "encoding":{"x":{"field":"x","title":"x","type":"quantitative"},
               "y":{"field":"y","title":"y","type":"quantitative"}},
   "height":280,"mark":"line","title":"Squares","width":480}
  ```

  `bar_plot` and `scatter_plot` differ in `mark` (`"bar"`, `"point"`); a list of texts
  along `x` is `"type":"nominal"`. `histogram` bins `x` (`"bin":{"maxbins":10}`) and counts
  (`"y":{"aggregate":"count"}`). Tests: `crates/graph-html/tests/notebook_graph.rs`.
- Cost today: a line plot of 200 points takes 0.12 s to work out in a debug build. The JSON
  is written by the library's `json`, a struct that combines with itself for every point,
  and its `replace`, `split` and `join` are worked out as written (the evaluator no longer
  works out again a struct given the same values as one before; IMPLEMENTATION_LOG).

## 5. The ops (`graph-patch.js`)

`GraphPatch.apply(root, ops)` does each op in order. `root` is the element the ops are
about; a path is the positions to follow from it through `childNodes` (texts and comments
count), read against the page as the ops before left it.

| Op | Does |
| --- | --- |
| `{"op":"text","path":[0,1],"text":"Bob"}` | the text node at the path says this |
| `{"op":"set_attr","path":[0],"name":"class","value":"user"}` | sets the attribute (and the property, for `value`, `checked`, `selected`) |
| `{"op":"remove_attr","path":[0],"name":"disabled"}` | removes it |
| `{"op":"move","path":[1],"from":2,"to":0}` | takes child `from` of the element out and puts it in at `to`: the node itself is moved |
| `{"op":"insert","path":[1],"at":0,"html":"<li>…</li>"}` | puts one new child in |
| `{"op":"remove","path":[1],"at":3}` | takes a child out |
| `{"op":"replace","path":[1,0],"html":"…"}` | the node at the path is another one now |
| `{"op":"html","path":[1],"html":"…"}` | all that is inside the element |

`graph_html::patch` makes them (`diff`), writes them as JSON (`OpsJson`, `MessagesJson`),
and has a small tree to try them on (`Dom`), which the tests use to check that the ops of
any two pages turn one into the other (2000 random pairs). Paths rely on the browser
holding the page as it was written: texts side by side are one text node, an empty text is
none, and HTML the browser repairs while reading (a `<tr>` straight in a `<table>`, a `<div>`
in a `<p>`) breaks them. Then `apply` throws, and the fall-back is to morph.

## 6. What is not there

- **A Markdown renderer** (section 2).
- **Several series in one plot, colours, axes' scales and formats.** `spec` is an ordinary
  struct, so `{ ..trip.spec, mark: "area" }` changes one, and a struct with `Plot`'s two
  fields and any Vega-Lite spec is a plot; the library has only the four shapes asked for.
- **Images as bytes** (`image/png`): the language has no bytes.
- **A display of several values from one cell** (Jupyter's `display(a); display(b)`): a
  cell has one value. A list of plots is shown as a list (text). Open question 65.
- **Rust-run plots**: `zip` of lists that arrive while the program runs is not built (book
  section 16), so a plot of data given by Rust has no Rust form yet. In the notebook every
  value is known when a cell is worked out, so this does not come up there.

## 7. One test of the notebook's that this branch breaks

`crates/graph-web/tests/page_example.rs`, `the_page_and_each_view_preview_as_html_with_names_escaped`,
asks the reactive page for `(header & { show_user: p.profile, current: "u1" }).html`. The
example's layer is now called `banner` (a program's `header` would hide the `header`
element in the whole file) and has a `view`, an element, not an `html`. The line that
passes is:

```rust
("(render & { of: banner & { show_user: p.profile, current: \"u1\" } }).html", "<header>"),
```

Everything else that test asks (`p.html`, `p.top`, `p.side`, `p.talk`, the escaping) holds
as before, and `page_speed.rs` passes within the notebook's limits. `crates/graph-web` was
not edited.
