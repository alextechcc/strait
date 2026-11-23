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
tag Inc;
tag Reset;

counter: Reducer & {
    model:  Count,
    start:  0,
    update: { was: Count, message: Inc | Reset,
        now: Count & match message {
            Inc   => [was + 1, 999].min,
            Reset => 0,
        },
    },
    view:   div & { class: "counter", body: [
        span   & { body: f"{model}" },
        button & { key: "inc",   body: "+1",    onclick: Inc },
        button & { key: "reset", body: "reset", onclick: Reset },
    ] },
};
```

This is `crates/graph/examples/state/reducer_local.graph`.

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
Then a component sends a message that says which one it is, and the page's `update` hands
it on:

```graph
Count: in 0..=999;
tag Inc;
tag Reset;
Side:    in ["a", "b"];
Message: { side: Side, says: Inc | Reset };
Model:   { a: Count, b: Count };

// what one message does to one count
step: { was: Count, message: Inc | Reset,
    now: Count & match message {
        Inc   => [was + 1, 999].min,
        Reset => 0,
    },
};

// a counter that only shows: its count is given, its buttons say which side they are
tally: { side: Side, count: Count,
    view: div & { key: side, class: "counter", body: [
        span   & { body: f"{count}" },
        button & { key: "inc",   body: "+1",    onclick: { side, says: Inc } },
        button & { key: "reset", body: "reset", onclick: { side, says: Reset } },
    ] },
};

page: Reducer & {
    model:  Model,
    start:  { a: 0, b: 0 },
    update: { was: Model, message: Message,
        now: Model & match message.side {
            // (inside `step & { … }`, `was` is step's own: `^was` is the model's)
            "a" => {
                a: (step & { was: ^was.a, message: ^message.says }).now,
                b: was.b,
            },
            "b" => {
                a: was.a,
                b: (step & { was: ^was.b, message: ^message.says }).now,
            },
        },
    },
    view: div & { id: "app", body: [
        tally & { side: "a", count: model.a },
        tally & { side: "b", count: model.b },
    ] },
};
```

This is `crates/graph/examples/state/reducer_global.graph`: two counters that show a count
and send a message, and one `page` that keeps both counts. `step` is what one message does to
one count; the page's `update` hands it the count the message is for. Inside
`step & { … }`, `was` and `message` are `step`'s own fields, so the page's are `^was` and
`^message`. A run of five clicks (`a` +1, `a` +1, `b` +1, `a` reset, `a` +1):

```graph
check: (run & {
    update:   page.update,
    start:    page.start,
    messages: [
        { side: "a", says: Inc },
        { side: "a", says: Inc },
        { side: "b", says: Inc },
        { side: "a", says: Reset },
        { side: "a", says: Inc },
    ],
}).now;
check: { a: 1, b: 1 };
```

A list of rows is kept the same way: a message says which row, and an arm walks the rows and
hands that one its message. One thing is not built yet: a new member added at the end of a
list inside `Model & …` (`todos: [..was.todos, new]`) is refused (`E-NOT-LIST`), while one
added at the front (`[new, ..was.todos]`) builds.

`tally` is not a `Reducer`, so its click goes up to `page`, the nearest component that is. Local or global is a choice of where the model sits, not a different idea: a local
row is short, but its parent cannot read it (the page could not count the rows that are
done); a global model can be read by everything, at the cost of the one passing arm.

## Keeping the messages

Give `keep_messages: true` (it is `false` unless given) and the host also keeps every
message, in order, in the field `messages`:

```graph
// the same counter, keeping its messages: for undo and replay
kept: { ..counter, keep_messages: true, messages: [Inc | Reset; _] };

page: div & { id: "app", body: [
    counter & { key: "a" },
    counter & { key: "b" },
    kept & { key: "k" },
] };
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
run: { update: { was: _, message: _, now: _ }, start: _, messages: List,
    states: [start, ..[
        (update & { was: states[at], message: messages[at] }).now
        for at in 0..messages.len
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
// a run of clicks, worked out when compiling
check: (run & { update: counter.update, start: 0, messages: [Inc, Inc, Reset, Inc] }).now;
check: 1;
```

Inc gives 1, Inc 2, Reset 0, Inc 1. The page's reducer is tested the same way, above.
