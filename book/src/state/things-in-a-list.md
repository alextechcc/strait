# Rows in a list

Each row of a todo list is a value with an identity of its own, a handler with its own input
for its `Toggle` and `Delete`. A row made in a `for` is given its id by a key that stays with
it, `id[k]` ([Identity](../structs/identity.md)); an event's `place` is a good one. The rows
are kept by key in an `OrderedMap` ([Values by key, in
order](../library/values-by-key-in-order.md)):

```graph
Add:    { id, title: Str };  // to the list
Toggle: { id };              // to a row
Delete: { id };              // to a row

Row: EventHandler: {
    receive: None | Toggle | Delete,
    title:   Str,
    done:    [t for t: Toggle in received].len % 2 == 1,
    deleted: received is [.., Delete, ..],
};
Todos: EventHandler: {
    receive: None | Add,
    rows: OrderedMap: { pairs: [
        [a.place, Row: { id: id[a.place], title: a.title }]
        for a in received.reversed
    ] },
    shown: [r.title for r: { deleted: false } in rows.values],
};
todos: Todos: { id };
```

An `Add` sent to `todos` makes a row, keyed by the `Add`'s place, which never changes. A
`Toggle` sent to `todos.rows.at[1]` goes into that row's input alone (a host names it
`todos → rows → 1`). Places count the events that went inside, from 0:

```text
App::new()                                     no event has a place yet
app.handle(Add: { to: todos, title: "milk" })   the row at 0
app.handle(Add: { to: todos, title: "eggs" })   the row at 1
app.handle(Toggle: { to: todos.rows.at[1] })    the row at 1 is done
app.handle(Delete: { to: todos.rows.at[0] })    todos.shown is ["eggs"]
```

A row is made in one place, and what is shown is chosen by keeping some of them
(`{ deleted: false }`): a row built in another list would have another path, so another id
and an empty input. A row made while the program runs takes its first look when it is first
met ([A run](a-run.md)). [The page](the-page.md) shows these rows in a browser, each known by
its key.
