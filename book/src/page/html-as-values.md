# HTML as values

The [reactive page case study](README.md), first part: the HTML library's elements.

A page is written as it is in HTML. The HTML library (`crates/graph-html/html.graph`) has
one struct for each element, and nothing else is needed to write one down: the attributes
HTML knows for it are its fields, and what is inside it is its field `inner`.

```graph
// not in the example: the library's own first example
greeting: P: { class: "lead", inner: H1: { inner: f"Hello {name}" } };
```

`greeting` is `<p class="lead"><h1>Hello Ann</h1></p>`, as a value: a struct with three fields,
one of which holds another struct. Each element is one line of the library, and giving it
fields is the `:` of [Combining](../set-operations/combining.md):

```graph
P:    Element: { element: "p" };
Span: Element: { element: "span" };
Br:   VoidElement: { element: "br" };
```

- **`inner` is what is inside**: a text, a number, an `Html` (an element, a component
  ([The component](the-component.md)), or a text of HTML), or a list of these; lists inside
  are flattened, so `inner: "Save"` and `inner: ["Save"]` are one page. A list of rows is a
  walk: `Ul: { inner: [Li: { inner: w } for w in words] }`. Anything else in an `inner` (a
  `Bool`, an id, a struct that is not `Html`) does not build. (`body` is the `<body>` element
  only.)
- **A field is an attribute when HTML knows it for that element.** The library holds the
  standard's table of attributes (below): `class`, `id`, `title`, `hidden` and the other
  global ones on every element, and each element's own (`href` on an `A`, `placeholder` on an
  `Input`, `checked` on an `Input`). A field the table names for the element is written as
  that attribute, and its value must be in the set the table gives it: `tabindex: 2` builds,
  `tabindex: "two"` does not, nor `loading: "soon"` on an `Img` (`"lazy" | "eager"`).
- **Every other field is the element's own**, and HTML never sees it: a component's `color`,
  a row's `done` ([The component](the-component.md)). There is nothing to leak.
- **Names.** An attribute's field is its name with `_` for `-`, so `accept_charset` is
  `accept-charset` and `aria_label` is `aria-label`. A word of the language is a name before
  `:` like any other ([Basic syntax](../getting-started/basic-syntax.md#names)), so
  `Label: { for: "q" }` and `Input: { type: "checkbox" }` are written as HTML writes them. An
  attribute that is `true` is written alone (`disabled`), one that is `false` is left out,
  a number is written as it is, and a list of class names (`class: ["btn", "w-full"]`) with a
  space between each two (an empty one left out).
- **The attributes HTML names by a pattern are a rule over field names** ([Rules](../for/rules.md)):
  `PatternAttributes: { fields[k: PatternName]: … }` says every `data_…` field of an element is a text, and every `aria_…`
  field is in the set ARIA gives it (`aria_hidden: Bool`, `aria_live: "off" | "polite" |
  "assertive"`, `aria_level: Int`), else a text. An ARIA `Bool` is written as a text
  (`aria-hidden="true"`). A quoted name (`"data-row": "4"`) is written as it is spelt.
- **Attributes no library knows are entries of `x_attrs`**, keyed by their names: `Button: {
  x_attrs["my-flag"]: "on" }` is `<button my-flag="on">`. A library adds its own attributes to the table, so they stand at
  the top level and are checked: with `include "htmx.graph";`, `Button: { hx_post: "/save" }`
  is `<button hx-post="/save">`, and `hx_swap: "morf"` does not build.
- **No attribute runs a script.** HTML's event handler attributes (`onclick`, `oninput`) are
  not in the table: an element takes the browser's events by naming them in its
  `match event`, as any value that handles events does ([The page](../state/the-page.md)).
- **Nobody escapes anything.** A text is escaped where it is written out, whether it is
  inside an element or the value of an attribute, so a name a user typed is safe wherever
  it is put. An `Html` is put in as it is, so nothing is escaped twice.
- **`key` says which element this is** among its neighbours when the page changes
  ([Changing the page in place](changing-the-page-in-place.md)), made by the program from
  a handle it has (`key: f"todo-{n}"`): what the page's diff matches, not the value's
  identity. It is not written into the HTML, and neither is `on_removed`, what the element is
  sent when it leaves the page (`Removal` when it has none).

## Bold, italic and direct HTML

Bold and italic are elements like any other: `p: { inner: ["Made with ", i: { inner: "care"
}] }` is `<p>Made with <i>care</i></p>`. A text of HTML written by hand, `Html: f"<i>{word}</i>"`,
is also an `Html` and goes in an `inner` as it is, its holes escaped; it is for markup a
program already trusts (a fragment a server sent, a snippet of a document). It is not how a
page is built: an element is a value whose attributes are checked and whose parts the page
can change one by one, and a text of HTML is one piece the page can only replace whole.

## The table of attributes

The attributes the library knows are a table generated from the WHATWG HTML standard's index
of attributes (`crates/graph-html/standard/`, written into `html.graph` by `cargo graph
html-attributes`, which a test runs to check the file is what the standard gives). Each row
says which elements the attribute is on (none: every element) and the set of its values:

```graph
// not in the example: three rows of the library's table
html_attributes: {
    class:    { set: Tokens },
    href:     { on: ["a", "area", "base", "link"], set: Str },
    tabindex: { set: Int },
};
```

`is_attribute` is the test a field passes to be written out, a rule read at the element's tag
and the field's name: a name of HTML's patterns, or a name of the table that is on every
element or on this one.

```graph
is_attribute[{ element, field }]: match field {
    PatternName                => true,
    known: in attribute_names => match html_attributes.fields[known] {
        { on: tags } => element is in tags,
        _            => true,
    },
    _                          => false,
};
```

A library adds a row with a statement about a field of the table, wherever it is written:
`htmx.graph` says `html_attributes.hx_post: { set: Str };`, and so on for each of htmx's
attributes.

## Every element is `Html`

The library's `Html` ([Templates](../library/templates.md)) is the set of HTML values. A text of HTML with holes is
one (`Html: f"<b>{name}</b>"`), and so is every element: `Element` narrows `Html`, so
`greeting is Html` holds, and nothing says so again. Each has its text in the field `html`:

```graph
Html: {
    content_type: "text/html",
    template:     Str,
    values:       List,
    html: format[{
        text: template,
        with: [
            match one {
                number: Number | F64 | F32 => number,
                _ => (html_part: { part: one }).html,
            }
            for one in values
        ],
    }],
    display: html,
};

html_part: {
    part: _,
    html: Str: match part {
        words: Str => (esc: { text: words }).html,
        number: Number | F64 | F32 => f"{number}",
        many: List => (join: {
            parts: [(html_part: { part: one }).html for one in many],
            by:    "",
        }).text,
        other => (html_text: { markup: other }).html,
    },
};

html_text: { markup: { content_type: "text/html", html: Str }, html: markup.html };
```

A hole is filled as HTML fills it: a text escaped, a number written, an `Html` put in as its
`html` (read by `html_text`, which a `Bool`, an id or a struct of another `content_type`
does not fit, so such a value in a hole or an `inner` does not build), a list each of its
members side by side. An element is such a text with holes, written as one: its
tags, with holes for its name, its attributes and what is inside it. (An `f"…"` is a `Str`;
`Html` narrowed by one takes its `template` and `values`, so an element is markup, not a
`Str`.)

```graph
Element: Html: {
    element: Str,
    self:    f"<{element}{(attrs_of: { el: ^self, element }).attrs}>{[inside for [\"inner\", inside] in self.fields]}</{element}>",
    (match self { { on_removed: hook } => hook is Hook, _ => true }): true,
}: PatternAttributes: GlobalAttributes: AddedAttributes;
```

The three rules over field names it is narrowed by (each written `fields[k: …]: …`) give its
attributes their sets: `PatternAttributes` those
HTML names by a pattern, `GlobalAttributes` those of every element, and `AddedAttributes`
those a library adds; an element with attributes of its own is narrowed by its rule as well
(`Input: InputAttributes;`).

(An element with nothing inside, such as `Br`, is a `VoidElement`: `"<{}{}>"`, its name and its
attributes.) So an element's `html` is made from what is inside it, each child written as its own
`html`: `greeting.html` is the whole page, and no part of it is written out by hand. The
attributes are whatever fields a program gave the element, so its definition cannot name
them. It reads the element instead: `self` is the element being written out, with every field
it was given later ([The whole value: `self`](../names/naming-the-value.md)), and `attrs_of` walks it (`^self` in the braces
given to `attrs_of`, whose own `self` is that struct), `for [field, given] in el.fields`. What the braces say of `self` they say
of the element: it is the text with holes. A walk reads
the names, and a value only where it is used, so the element's own `values` and `html`, which
are being worked out, are passed over by name and never read. A field is written when
`is_attribute` says so for the element's tag, then each entry of its `x_attrs`, walked `for
[name, given] in el.x_attrs`; an element
that handles events is written `hears`, so the browser knows it listens. Each attribute is
an `Html` too, ` name="value"`, its value escaped where it is put in its hole. `esc` is four
`replace`s, written once in the library; it is the only place a text is escaped.

The element is also what Rust reads: the same tree, kept by the runtime that changes a page
in place ([Changing the page in place](changing-the-page-in-place.md)), or, from Rust that `graph!` generates, the element's `html`
([What Rust runs](what-rust-runs.md)).

In a pattern, a name defined at the top of a file means its set ([Data structures](../data/README.md)).
The elements are named as the sets they are, capitalized (`A`, `B`, `Li`, `Header`), so a
pattern's own names in lowercase (`for [a, b] in pairs`) are new names with the library
included; the capital is a convention, and no rule reads it (the tag written is the
element's `element`). A layer of the page cannot be called `Header`, though: that would hide
the element in the whole file ([Where a name is looked for](../names/where-a-name-is-looked-for.md)).
