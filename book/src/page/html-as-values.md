# HTML as values

The [reactive page case study](README.md), first part: the HTML library's elements.

A page is written as it is in HTML. The HTML library (`crates/graph-html/html.graph`) has
one struct for each element, and nothing else is needed to write one down: its attributes
are its fields, and what is inside it is its field `body`.

```graph
p & { class: "lead", body:
    h1 & { body: f"Hello {name}" },
} -> greeting;
```

`greeting` is `<p class="lead"><h1>Hello Ann</h1></p>`, as a value: a struct with three fields,
one of which holds another struct. Each element is one line of the library, and giving it
fields is the `&` of [Combining](../set-operations/combining.md):

```graph
p:    { element: "p" };
span: { element: "span" };
```

- **`body` is what is inside**: a text, a number, an element, an `Html` ([The library](../library/README.md)),
  anything with a `view` (a component, [The component](the-component.md)), or a list of these. A list is written as any
  list is, so a list of rows is a walk: `ul & { body: [li & { body: w } for w in words] }`.
- **Every other field is an attribute.** Its name is the attribute's with `_` for `-`, so
  `hx_post` is `hx-post` and `data_id` is `data-id`. A `_` at the end is left out, for the
  names the language or the library keeps: `type_` (a struct's `type` is its check), `for_`, `min_`, `max_`. An attribute that is
  `true` is written alone (`disabled`), one that is `false` is left out, and a number is
  written as it is.
- **Nobody escapes anything.** A text is escaped where it is written out, whether it is
  inside an element or the value of an attribute, so a name a user typed is safe wherever
  it is put. An `Html` is finished text and is put in as it is.
- **`key` says which element this is** among its neighbours when the page changes ([Changing the page in place](changing-the-page-in-place.md)).
  It is not written out.

The element is the page as data. Two things are read from it, both through the library's
`render`, an ordinary struct:

```graph
render: { of: _,
    nodes: (^nodes & { of }).list,
    html:  (write & { nodes }).html,
};
```

`(render & { of: page }).nodes` is the same page as a flat list of nodes in document order:
an element is its opening node, the nodes of what is inside it, and a closing node. A node is
one of four structs, told apart by its field `node` ([Compile time and run time](../compile-and-run-time/README.md)):

```graph
Attr:  { name: Str, value: Str };
Open:  { node: "open", kind: Str, key: Str, attrs: [Attr; _] };
Text:  { node: "text", words: Str };
Raw:   { node: "raw", html: Str };
Close: { node: "close", kind: Str };
```

`(render & { of: page }).html` is the nodes written out, an `Html`, so the notebook previews
it as a page. Making the nodes is ordinary code: a `match` on what is inside (a text, a
number, a list, an element), and the element's attributes read by walking it with `for` ([The library](../library/README.md)). Writing them out is a `match` on which of the four a node is:

```graph
node_html: { node: _,
    html: match node {
        opening & Open => (format & { text: "<{}{}>", with: [
            opening.kind,
            (join & {
                parts: [(attr_html & { attr: one }).html for one in opening.attrs],
                by:    "",
            }).text,
        ] }).value,
        words & Text    => (esc & { of: words.words }).html,
        finished & Raw  => finished.html,
        closing & Close => f"</{closing.kind}>",
    },
};
```

`esc` is four `replace`s, written once in the library; it is the only place a text is
escaped.

In a pattern, a name defined at the top of a file means its set ([Data structures](../data/README.md)), and the
elements are such names: with the library included, `for [a, b] in pairs` asks for pairs of
an `a` element and a `b` element, and keeps none. A program that includes the library names
what its patterns make with words that are not elements, as the example does (`who`,
`said`). A layer of the page cannot be called `header` either: that would hide the element
in the whole file ([Where a name is looked for](../names/where-a-name-is-looked-for.md)), so the example's is `banner`.
