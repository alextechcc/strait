# Templates

Texts with holes kept as structs, for the notebook and for HTML.

The library provides renderable templates as ordinary structs:

```graph
Template: { text: Str, with: List,
    value:   (format & { text, with }).value,
    display: value,
};
Html: Template & { content_type: "text/html" };
```

The notebook renders a `Template` as its formatted text, and its `Html` subtype as HTML.
For `page: { name: "hello", html: Html & t"<p>{name}</p>" };`, asking for `page` shows the
struct; asking for `page.html` previews the HTML. `Html & t"<p>{name}</p>"` is
`Html & { text: "<p>{}</p>", with: [name] }`. A string, or a struct that
merely has a field named `html`, has no preview. Runtime always shows the value tree.

A template's `display` is its `value`, so a hole writes a template as its finished text.
An `Html` in a hole of another `Html` is put in as it is:

```graph
name: "hello";
part: Html & t"<b>{name}</b>";
whole: Html & t"<p>{part}</p>";          // whole.value is "<p><b>hello</b></p>"
```

Nothing is escaped on the way: a hole writes a text exactly as it is, in an `Html` as
anywhere else. A text that should not be read as HTML, such as a name a user typed, is not
put in a hole: it is given as a text to an element of the HTML library ([Case study: a reactive page](../page/README.md)), which
escapes it where it is written. A page is better written with those elements than as a text
with holes; an `Html` is what they give, and what is used for HTML that is already finished.
HTML form controls whose `name` identifies a Graph input (such as `page.name`) edit that
input in the notebook; dependent outputs are recomputed by Graph and patched in place.
