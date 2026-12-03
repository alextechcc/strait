# Templates

Texts with holes kept as structs, for the notebook and for HTML.

The library provides renderable templates as ordinary structs:

```graph
Template: {
    template: Str,
    values:   List,
    text:     Str,  // provided: Rust's `format!`
};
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
```

`f"…"` is a `Template` ([Texts with holes](texts-with-holes.md)), and a template is a `Str`:
the text its parts write (its `text`), shown as that text. An `Html` is shown as HTML, its
`html`. For `page: { name: "hello", html: Html: f"<p>{name}</p>" };`, asking for `page` shows
the struct; asking for `page.html` previews the HTML. `Html` is no `Str`: narrowed by a
template it takes the template's `template` and `values`, so `Html: f"<p>{name}</p>"` is
`Html: { template: "<p>{}</p>", values: [name] }`, markup whose text is its `html`. A string,
or a struct that merely has a field named `html`, has no preview. Runtime always shows the
value tree.

An element of the HTML library is written the same way, `Html: f"<{e.element}…>{…}</{e.element}>"`,
and its other fields are its attributes (an `input`'s `value` among them).

`Html` is the set of HTML values, told apart by its `content_type`. A text of HTML with holes
is one, and so is every element and component of the HTML library ([HTML as values](../page/html-as-values.md)): each
is a text of HTML with holes, and has its text in `html`.

A hole of an `Html` is filled as HTML fills it (`html_part`): a text is escaped, a number is
written (with its format, `{x:.1}`), an `Html` is put in as it is, and a list is each of its
members side by side:

```graph
name:  "Tom & Jerry";
part:  Html: f"<b>{name}</b>";  // part.html is "<b>Tom &amp; Jerry</b>"
whole: Html: f"<p>{part}</p>";  // whole.html is "<p><b>Tom &amp; Jerry</b></p>"
```

So a name a user typed is safe in a hole, and nothing is escaped twice: no program escapes a
text itself. `esc`, four `replace`s, is the one definition of escaping, and only the library
uses it. A text written into HTML escaped and nothing else is `Html: f"{name}"`. A
`Template` read as a text fills its holes as `format` writes them: it escapes nothing.

A page is better written with the elements of the HTML library than as a text with holes;
a text of HTML is for HTML that is already finished.
HTML form controls whose `name` identifies a Graph input (such as `page.name`) edit that
input in the notebook; dependent outputs are recomputed by Graph and patched in place.
