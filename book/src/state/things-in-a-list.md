# Things in a list

Each row of a todo list is a thing of its own, with its own input for its `Toggle` and
`Delete`. A row made in a `for` is given its id by a key that stays with it, `id[k]`
([Identity](../structs/identity.md)); an event's `place` is a good one. The rows are kept by
key in an `OrderedMap` ([Values by key, in order](../library/values-by-key-in-order.md)):

```graph
Add:    { id, title: Str };  // to the list
Toggle: { id };              // to a row
Delete: { id };              // to a row

Row: {
    steps:   [Toggle | Delete; _],
    title:   Str,
    done:    [t for t: Toggle in steps].len % 2 == 1,
    deleted: steps is [.., Delete, ..],
};
Todos: {
    steps: [Add; _],
    rows: OrderedMap: { pairs: [
        [a.place, Row: { id: id[a.place], title: a.title }]
        for a in steps.reversed
    ] },
    shown: [r.title for r: { deleted: false } in rows.values],
};
todos: Todos: { id };
```

An `Add` sent to `todos` makes a row, keyed by the `Add`'s place, which never changes. A
`Toggle` sent to `todos.rows.at[4]` goes into that row's input alone (a host names it
`todos → rows → 4`).

```text
App::new()                                     Start is place 0, its RunDone 1
app.handle(Add: { to: todos, title: "milk" })   the row at 2
app.handle(Add: { to: todos, title: "eggs" })   the row at 4
app.handle(Toggle: { to: todos.rows.at[4] })    the row at 4 is done
app.handle(Delete: { to: todos.rows.at[2] })    todos.shown is ["eggs"]
```

A row is made in one place, and what is shown is chosen by keeping some of them
(`{ deleted: false }`): a row built in another list would have another path, so another id
and an empty input. [The page](the-page.md) shows these rows in a browser, each known by its
key.
