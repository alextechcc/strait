# Receivers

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
in `listens_to` (`[]` unless given). Ids are compared, never values: a thing addressed while
its count was 0 still receives once its count is 1.

**Its own mail.** A counter with an id hears what is sent to it:

```graph
OnClick: { id };
Counter: Receiver: { count: events_in.len };
counter: Counter: { id };
```

**A channel, and another thing.** A log hears what is sent to the channel `"all"` and what
is sent to the panel:

```graph
panel: Receiver: { id };
log:   Receiver: { listens_to: ["all", panel], lines: [e.id for e in events_in] };
```

The log has no id, so nothing can address it; it only listens. The panel hears its own mail
as the counter does, and the log hears it too.

**Only the newest.** Three fields of a form, each hearing only what is sent to it, and
showing only its newest event:

```graph
Typed: { id, text: Str };
Field: Receiver: { text: events_in[-1].text ?? "" };
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
```

`events_in[-1]` is the newest event, and `None` when there is none, so `?? ""` gives the
start ([Lists](../data/lists.md)). None of the three needs an earlier value of itself, so
none is a [Machine](machines.md).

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
