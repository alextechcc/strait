# Reducers: messages folded into state

A button holds a **message**: plain data that says what happened, such as `Inc`. A struct
named `update` says what a message does: given the state as it `was` and a `message`, it
says what the state is `now`. The host keeps the state (the **model**), and on a click works
out `(update & { was: model, message }).now`, keeps that, and redraws. Applying `update` to
each message of a list in turn, starting from `start`, is called **folding** the messages
into the state; a struct that does it is a **reducer** (Elm calls it `update`, Redux a
reducer). A component's reducer is its field `update`, so it is named for what it is: the
counter's is `counter.update`.

## The counter, with its own reducer

```graph
include "html.graph";
Count: in 0..=999;
tag Inc; tag Reset;

counter: Reducer & {
    model:  Count,
    start:  0,
    update: {
        was:     Count,
        message: Inc | Reset,
        now:     Count & match message {
            Inc   => [was + 1, 999].min,
            Reset => 0,
        },
    },
    view: div & { body: [
        p      & { body: f"{model}" },
        button & { body: "+1",    onclick: Inc },
        button & { body: "reset", onclick: Reset },
    ] },
};
```

`Reducer &` says this component keeps a model. `view` reads `model`, and the host gives it.
A message the `update` has no `now` for is not this component's: it goes on outward.

## What a click does

| Click | Message | `was` | `now`, kept as `model` |
| --- | --- | --- | --- |
| +1 | `Inc` | 0 | 1 |
| +1 | `Inc` | 1 | 2 |
| reset | `Reset` | 2 | 0 |

The buttons hold the same two messages whatever the count is, so a click that arrives late
still means "add one". `now: Count & …` makes the compiler prove every new count is in
`Count`, once, not at each click.

## One reducer for the whole page

A counter that keeps its own model is a **local** reducer: the host keeps one model per
component, by `key`. Or a page can have one model for everything, and one `update` for it.
Then a row sends a message that says which row it is, and the page's `update` has one arm
that hands the row its message:

```graph
tag Add; tag Toggle;
Todo:    { id: Nat, done: Bool };
Model:   { count: Count, todos: [Todo; _] };
Message: Inc | Reset | Add | { row: Nat, says: Toggle };

todo: {
    it:     Todo,
    update: {
        was:     Todo,
        message: Toggle,
        now:     Todo & { id: was.id, done: not was.done },
    },
    view: li & { key: it.id, body: [
        f"task {it.id}",
        button & { body: "done", onclick: { row: it.id, says: Toggle } },
    ] },
};

page: Reducer & {
    model:  Model,
    start:  { count: 0, todos: [] },
    update: {
        was:     Model,
        message: Message,
        now:     Model & match message {
            Inc   => { ..was, count: [was.count + 1, 999].min },
            Reset => { ..was, count: 0 },
            Add   => { ..was, todos: [..was.todos, { id: was.todos.len, done: false }] },
            { row: n, says: m } => { ..was, todos: [
                match t.id == n {
                    true  => (todo.update & { was: t, message: m }).now,
                    false => t,
                }
                for t in was.todos
            ] },
        },
    },
    view: div & { body: [
        p      & { body: f"{model.count}" },
        button & { body: "+1",    onclick: Inc },
        button & { body: "reset", onclick: Reset },
        button & { body: "add",   onclick: Add },
        ul & { body: [todo & { it: t } for t in model.todos] },
    ] },
};
```

`todo` is not a `Reducer`, so its click goes up to `page`, the nearest component that is. Local or global is a choice of where the model sits, not a different idea: a local
row is short, but its parent cannot read it (the page could not count the rows that are
done); a global model can be read by everything, at the cost of the one passing arm.

## Keeping the messages

Give `keep_messages: true` (it is `false` unless given) and the host also keeps every
message, in order, in the field `messages`:

```graph
counter_kept: counter & { keep_messages: true };
```

The model is worked out exactly as before. The list is what the user did, so it can be shown,
saved, sent, or replayed: folding it again with the same `update` from `start` gives the same
model. `app.undo(path)` drops the last message and folds again; `app.replay(path)` folds
them all again from `start`. (An undo the page
itself offers can also be written without this: keep the past counts in the model, and let
an `Undo` message drop the last.)

The library's `run` does the folding, in tests. There is nothing special in it: it is a list
that reads itself (each member worked out from the one before it), and `now` is its last
member. You give `update`, `start` and `messages`, and read `now`; `states` is its own:

```graph
run: {
    update:   _,
    start:    _,
    messages: List,
    states:   [start, ..[
        (update & { was: states[n], message: messages[n] }).now
        for n in 0..messages.len
    ]],
    now: states[messages.len],
};
```

## For and against

- All the logic is in one place, `update`, and every new model is proved to be in its set.
- Messages are small and stay right however late they arrive.
- Memory is the model; with `keep_messages`, the messages too, growing with each click.
- More to write than [fields](fields.md): a message to name and an arm for it.
- A global model needs an arm to pass rows their messages; a local one cannot be read by its
  parent.

## Testing a run

```graph
check: (run & { update: counter.update, start: 0, messages: [Inc, Inc, Reset, Inc] }).now;
check: 1;
```

Inc gives 1, Inc 2, Reset 0, Inc 1. The page's reducer is tested the same way:
`(run & { update: page.update, start: page.start, messages: [Add, { row: 0, says: Toggle }] }).now`
is a model with one todo, done.
