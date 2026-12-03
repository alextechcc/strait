# HTML as values

The [reactive page case study](README.md), first part: the HTML library's elements.

A page is written as it is in HTML. The HTML library (`crates/graph-html/html.graph`) has
one struct for each element, and nothing else is needed to write one down: its attributes
are its fields, and what is inside it is its field `body`.

```graph
// not in the example: the library's own first example
greeting: p: { class: "lead", body: h1: { body: f"Hello {name}" } };
```

`greeting` is `<p class="lead"><h1>Hello Ann</h1></p>`, as a value: a struct with three fields,
one of which holds another struct. Each element is one line of the library, and giving it
fields is the `:` of [Combining](../set-operations/combining.md):

```graph
p:    Element: { element: "p" };
span: Element: { element: "span" };
br:   VoidElement: { element: "br" };
```

- **`body` is what is inside**: a text, a number, an `Html` (an element, a component
  ([The component](the-component.md)), or a text of HTML), or a list of these. A list is written as any
  list is, so a list of rows is a walk: `ul: { body: [li: { body: w } for w in words] }`.
  Anything else in a `body` (a `Bool`, an id, a struct that is not `Html`) does not build.
- **Every other field is an attribute.** Its name is the attribute's with `_` for `-`, so
  `hx_post` is `hx-post` and `data_id` is `data-id`. A word of the language is a name before
  `:` like any other ([Basic syntax](../getting-started/basic-syntax.md#names)), so
  `label: { for: "q" }` and `input: { type: "checkbox" }` are written as HTML writes them. An
  attribute that is `true` is written alone (`disabled`), one that is `false` is left out,
  and a number is written as it is.
- **The attributes HTML names by a pattern are rules** ([Rules](../for/rules.md)):
  `PatternAttributes` says every `data_…` field of an element is a text, and every `aria_…`
  field is in the set ARIA gives it (`aria_hidden: Bool`, `aria_live: "off" | "polite" |
  "assertive"`, `aria_level: Int`), else a text. An ARIA `Bool` is written as a text
  (`aria-hidden="true"`). A quoted name (`"data-row": "4"`) is written as it is spelt, with no
  rule about it.
- **Nobody escapes anything.** A text is escaped where it is written out, whether it is
  inside an element or the value of an attribute, so a name a user typed is safe wherever
  it is put. An `Html` is put in as it is, so nothing is escaped twice.
- **`key` says which element this is** among its neighbours when the page changes ([Changing the page in place](changing-the-page-in-place.md)).
  It is not written out, and neither is `on_removed`, what the element is sent when it
  leaves the page (`Removal` when it has none).

## Every element is `Html`

The library's `Html` ([Templates](../library/templates.md)) is the set of HTML values. A text of HTML with holes is
one (`Html: f"<b>{name}</b>"`), and so is every element: `Element` narrows `Html`, so
`greeting is Html` holds, and nothing says so again. Each has its text in the field `html`:

```graph
Html: {
    content_type: "text/html",
    template:     Str,
    values:       List,
    html: (format: {
        text: template,
        with: [
            match one {
                number: Number | F64 | F32 => number,
                _ => (html_part: { part: one }).html,
            }
            for one in values
        ],
    }).value,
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
does not fit, so such a value in a hole or a `body` does not build), a list each of its
members side by side. An element is such a text with holes, written as one: its
tags, with holes for its name, its attributes and what is inside it. (An `f"…"` is a `Str`;
`Html` narrowed by one takes its `template` and `values`, so an element is markup, not a
`Str`, and its own fields, an `input`'s `value` among them, are its attributes.)

```graph
Element: Html: {
    element: Str,
    self:    f"<{element}{(attrs_of: { el: ^self }).attrs}>{[inside for [\"body\", inside] in self]}</{element}>",
    (match self { { on_removed: hook } => hook is Hook, _ => true }): true,
}: PatternAttributes;

NotAttr: in [
    ..[field for [field, _] in Element],
    ..handler_fields,
    "body",
    "key",
    "on_removed",
];
handler_fields: [
    ..[field for [field, _] in EventHandler],
    "send",
    "quiet",
    "at_most",
    "in_groups_of",
];
```

(An element with nothing inside, such as `br`, is a `VoidElement`: `"<{}{}>"`, its name and its
attributes.) So an element's `html` is made from what is inside it, each child written as its own
`html`: `greeting.html` is the whole page, and no part of it is written out by hand. The
attributes are whatever fields a program gave the element, so its definition cannot name
them. It reads the element instead: `self` is the element being written out, with every field
it was given later ([The whole value: `self`](../names/naming-the-value.md)), and `attrs_of` walks it (`^self` in the braces
given to `attrs_of`, whose own `self` is that struct). What the braces say of `self` they say
of the element: it is the text with holes. A walk reads
the names, and a value only where it is used, so the element's own `values` and `html`, which
are being worked out, are passed over by name and never read. Which names are not attributes
is not a list kept by hand: `NotAttr` is the fields `Element` itself is written with (its
own and `Html`'s), the fields of an `EventHandler` (an element that hears events is one, and
is written `hears` instead), and `body`, `key` and `on_removed`. A field somebody added is an attribute. Each attribute is
an `Html` too, ` name="value"`, its value escaped where it is put in its hole. `esc` is four
`replace`s, written once in the library; it is the only place a text is escaped.

The element is also what Rust reads: the same tree, kept by the runtime that changes a page
in place ([Changing the page in place](changing-the-page-in-place.md)), or, from Rust that `graph!` generates, the element's `html`
([What Rust runs](what-rust-runs.md)).

In a pattern, a name defined at the top of a file means its set ([Data structures](../data/README.md)), and the
elements are such names: with the library included, `for [a, b] in pairs` asks for pairs of
an `a` element and a `b` element, and keeps none. A program that includes the library names
what its patterns make with words that are not elements, as the example does (`who`,
`said`). A layer of the page cannot be called `header` either: that would hide the element
in the whole file ([Where a name is looked for](../names/where-a-name-is-looked-for.md)), so the example's is `banner`.
