# Things in a list

Each row of a todo list is a thing of its own: it hears its own `Toggle` and `Delete`. A row
made in a `for` is given its id by a key that stays with it, `id[n]`
([Identity](../structs/identity.md)), and the rows are kept by key in an `OrderedMap`
([Values by key, in order](../library/values-by-key-in-order.md)):

```graph
Add:    { id, title: Str };
Toggle: { id };
Delete: { id };

Row: Receiver: {
    title:   Str,
    done:    [t for t: Toggle in events_in].len % 2 == 1,
    deleted: events_in is [.._, Delete, .._],
};
Todos: Receiver: {
    adds: [added for added: Add in events_in],
    rows: OrderedMap: { pairs: [
        [n, Row: { id: id[n], title: adds[n].title }]
        for n in 0..adds.len
    ] },
    shown: [r.title for r: { deleted: false } in rows.values],
};
todos: Todos: { id };
```

An `Add` sent to `todos` makes a row. A `Toggle` sent to `todos.rows.at[1]` goes to that row
alone, found by following its id's path: `todos`, its `rows`, the key 1. Each row is keyed by
the number of its `Add`, which never changes, so a row keeps what it heard when others are
added; showing the rows in another order sorts `rows.values`, and moves no id.

```text
app.handle(Add: { to: todos, title: "milk" })   row 0
app.handle(Add: { to: todos, title: "eggs" })   row 1
app.handle(Toggle: { to: todos.rows.at[1] })    row 1 is done
app.handle(Delete: { to: todos.rows.at[0] })    todos.shown is ["eggs"]
```

A row is made in one place, and what is shown is chosen by keeping some of them
(`{ deleted: false }`): a row built in another list would have another path, so another id
and an empty history. [The page](the-page.md) shows these rows in a browser, each known by
its key.
