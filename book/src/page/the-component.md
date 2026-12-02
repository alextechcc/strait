# The component

The [reactive page case study](README.md) continued: a component that shows a user's name.

```graph
UserProfile: Component: {
    db:      {},
    user_id: Str,
    user:    (get: { from: db, at: user_id }).value,
    shown:   match user { Missing => user_id, name => name },
    class:   match user { Missing => "user missing", _ => "user" },
    view:    span: { class, body: shown },
};
```

`UserProfile` waits for two values: a database `db`, a map from ids to names, and a
`user_id`. Its `view` is the user's name in a `span`. A name that is not in the database is
`Missing` ([The library](../library/README.md)), and then the id is shown instead, marked so. `{ class }` gives the
`span` the `class` worked out beside it ([Where a name is looked for](../names/where-a-name-is-looked-for.md)).

A **component** is a struct that shows something, its `view`. The library says what that
means in one line:

```graph
Component: Html: {
    view:     { content_type: "text/html", html: Str },
    template: "{}",
    values:   [view],
};
```

A `Component` is an `Html` ([HTML as values](html-as-values.md)) whose text is its `view`'s (its `view` is said to
be what a `body` reads of an `Html`: its `content_type` and its text): it goes wherever an element
goes, and a page holding it is written out with it. Its own fields cannot be named `template`,
`values`, `html`, `content_type` or `display`: those are `Html`'s.
