# The component

The [reactive page case study](README.md) continued: a component that shows a user's name.

```graph
UserProfile: span: {
    db:      {},
    user_id: Str,
    user:    (get: { from: db, at: user_id }).value,
    shown:   match user { Missing => user_id, name => name },
    class:   match user { Missing => "user missing", _ => "user" },
    inner:   shown,
};
```

`UserProfile` waits for two values: a database `db`, a map from ids to names, and a
`user_id`. It is the user's name in a `span`. A name that is not in the database is
`Missing` ([The library](../library/README.md)), and then the id is shown instead, marked so.

A **component** is the element it narrows: `UserProfile: span: { … }` is a `span`, one node
of the page, with fields of its own. What the program holds is what the page shows: there is
no second value standing for it, and nothing to look through to find the node. Its tag is
the `span`'s, its `class` and its `inner` are the `span`'s, and `db`, `user_id`, `user` and
`shown` are its own: no attribute HTML knows has those names, so they are never written out
([HTML as values](html-as-values.md)). Given a user, it is

```text
<span class="user">Ann</span>
```

A component goes wherever an element goes, since it is one. Its own fields cannot be named
like an attribute its element has, or they would be written out: a component's heading is
`heading`, not `title` (every element's tooltip), and the library's daisyUI components call
their size `scale` (`size` is the width of an `input` or a `select`)
([Components and styles](components-and-styles.md)). Nor can they be named `template`,
`values`, `html`, `content_type` or `display`: those are `Html`'s.

A program that wants a custom element writes its tag as any element's is written,
`TodoRow: Element: { element: "todo-row" }`; nothing works a tag out from a component's name.
A custom element's own attributes are no attributes HTML knows, so they go in its `x_attrs`.
