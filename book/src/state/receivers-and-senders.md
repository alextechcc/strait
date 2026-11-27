# Receivers and senders

## Events and where they go

An **event** is a value carrying the id of its kind:

```graph
Event: { id: Id };
```

`OnClick: { id }` is a kind of event with nothing else in it; `Typed: { id, text: Str }`
carries the text typed. Sent, an event also says where it goes, in its `to`:
`Increment: { to: counter }`. There is no separate message type: where it goes is one more
field.

Where an event goes is an **address**: a thing, the id of one, or a named channel.

```graph
Topic:   Str;
Address: Entity | Topic | Id;
```

A thing is addressed by writing it (`to: counter`, `to: todos.rows.at[0]`): the event keeps
its id, which is all an address needs. A channel is any text (`to: "all"`); whoever lists it
hears what is sent there. A text is never a thing.

## The log

Every event sent so far is in the library's `events`, oldest first, each with the id of who
sent it (`None` for what the host hands in):

```graph
events: [{ from: Id | None, event: Event: { to: Address } }; _];
```

Nothing but `Receiver` reads it. The runtime appends to it: the events Rust hands in, and the
events things send each other, each after the event that caused it.

## Receiving

```graph
Receiver: r: { events_in: [
    l.event
    for l: { event: { to: { id: in (Hearing: { of: r }).ids }
        | in (Hearing: { of: r }).ids | in (Hearing: { of: r }).listens_to } } in events
] };
```

A receiver hears what is sent to its own id, when it has one, and to each address it lists
in `listens_to` (`[]` unless given; `Hearing` reads it with a `match`, so a receiver that
lists nothing need not say so). Ids are compared, never values: a thing addressed while its
count was 0 still receives once its count is 1.

A log that hears a channel and one thing:

```graph
OnClick:   { id };
Increment: { id };
panel:     Receiver: { id };
log:       Receiver: { listens_to: ["all", panel], lines: [e.id for e in events_in] };
```

It hears what is sent to `"all"` and to `panel`. The log has no id, so nothing can address
it; it only listens.

Three fields of a form, each hearing only what is sent to it, and none keeping anything but
its newest event:

```graph
Typed: { id, text: Str };
Field: Receiver: { text: events_in[-1].text ?? "" };
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
```

`events_in[-1]` is the newest event, and `None` when there is none, so `?? ""` gives the
start ([Lists](../data/lists.md)).

## Sending

```graph
Sender: s: { events_out: [Event; _], handled: (Handling: { of: s }).handled };
```

A sender sends `events_out`, the events caused by the newest event it handles, each time it
handles one. What it handles (`handled`) is every event it receives (`events_in`), or for a
machine its steps ([Machines](machines.md)). It is written for the newest event only: a
`match` on `events_in[-1]`. However often `events_out` is worked out, it is sent once, for the
event that caused it.

A panel that turns clicks into `Increment`s for a counter:

```graph
Counter: Receiver: { count: events_in.len };
counter: Counter: { id };
Panel: Receiver: Sender: {
    target: Address,
    events_out: match events_in[-1] {
        _: OnClick => [Increment: { to: target }],
        _          => [],
    },
};
front_panel: Panel: { id, target: counter };
```

The kind does not know who hears it; the instance fills in `target`, an ordinary field.
`Sender` comes after `Receiver`: it says nothing of `events_in`, and `:` may only say more.

- **No `to`: back to the sender.** An event sent with no `to` goes to the thing that sent it,
  which then needs `{ id }`. A thing never writes its own address: it could not, since a
  thing that held itself would be a value without end.
- **A reply goes to `from`.** The log keeps who sent each event, so whoever answers a request
  (the host reading a file) answers to that.
- **Forwarding is a copy with a new `to`**: `[{ ..e, to: t } for t in [a, b]]` sends one
  event to two places.
- **The order of `events_out` means something**: the events are appended in that order.

## Things in a list

Each row of a todo list is a thing with its own id, given by a key that stays with it
(`id[n]`, [Identity](../structs/identity.md)):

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
    adds: [a for a: Add in events_in],
    rows: OrderedMap: { pairs: [
        [n, Row: { id: id[n], title: adds[n].title }]
        for n in 0..adds.len
    ] },
    shown: [r.title for r: { deleted: false } in rows.values],
};
todos: Todos: { id };
```

An `Add` sent to `todos` makes a row; a `Toggle` sent to `todos.rows.at[1]` goes to that row
alone. Each row is keyed by the number of its `Add`, which never changes, so a row keeps
what it heard when others are added.

## Where listeners are found

An event addressed to a thing is delivered by following its id's path: from the statement,
through fields and keys, to the thing. A listener of a channel or of another thing's address
(`log` on `panel`) is found among the program's **live** values: those reached from its
statements through their fields, in written order. Some values are never live:

- a definition another statement narrows (`Counter` in `counter: Counter: { id }`): it is a
  kind, not a thing;
- a value whose `id` was made elsewhere: an event (its kind's id), or a thing that lives at
  its own place (a counter shown in a page's body is the counter, found where it is made);
- a copy of a value it is inside (a `Machine`'s `before` and `states`).

A value reached in two places is one live value, so it hears an event once.
