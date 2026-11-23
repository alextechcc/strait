# The component

The [reactive page case study](README.md) continued: a component that shows a user's name.

```graph
UserProfile: { db: {}, user_id: Str,
    user:  (get & { from: db, at: user_id }).value,
    shown: match user { Missing => user_id, name => name },
    class: match user { Missing => "user missing", _ => "user" },
    view:  span & { class, body: shown },
};
```

`UserProfile` waits for two things: a database `db`, a map from ids to names, and a
`user_id`. Its `view` is the user's name in a `span`. A name that is not in the database is
`Missing` ([The library](../library/README.md)), and then the id is shown instead, marked so. `{ class }` gives the
`span` the `class` worked out beside it ([Where a name is looked for](../names/where-a-name-is-looked-for.md)).

A struct with a `view` is a **component**: it goes wherever an element goes, and what is
written there is its `view`. Nothing declares it; having the field is enough ([A struct is an interface](../structs/types-and-interfaces.md)).
