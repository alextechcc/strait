# Handlers and topics

How a program takes what happens: events, the handlers that take them, and topics, lists of
events that anyone may read.

## Events and where they go

An **event** is a value carrying the id of its kind:

```graph
Event: { id: Id };
```

`OnClick: { id }` is a kind of event with nothing else in it; `Typed: { id, text: Str }`
carries the text typed. Sent, an event also says where it goes, in its `to`:
`Increment: { to: counter }`. Arriving, it is given its `place` in the whole run, which never
changes.

Where an event goes is an **address**: a value with an identity (into its input), or a list of
events itself.

```graph
Address: Entity | [Event; _];
```

## A value that handles events

One type handles events: `EventHandler`, written in the library. A handler writes `receive`,
the kinds of event it takes, as a set (`receive: SetTarget | Reading`). The library keeps the
rest, in pairs: one for this step, one for every step so far.

```graph
// (its rates, `rates`, `rate` and `steps`, are on the next page)
Init: { id };
EventHandler: h: {
    events:  [Event; _],
    receive: _,
    event:   Init | receive,
    sent: match [x for "send": x in h] {
        []           => [],
        [many: List] => [..many, ..(state.sent ?? [])],
        [None]       => state.sent ?? [],
        [one]        => [one, ..(state.sent ?? [])],
    },
    states: [
        {
            ..h,
            steps:  ^steps[k + 1..],
            events: match rates { [[], [], []] => ^steps[k + 1..], _ => ^events },
        }
        for k in 0..steps.len
    ],
    state: match event { Init => None, _ => states[0] },
};
```

| | this step | every step so far |
| --- | --- | --- |
| the event | `event`: this step's, `Init` at the start | `events`: every event it took, newest first (`Init` not counted) |
| the value before it | `state`: the handler before this event | `states`: the handler before each, newest first |

- **`event`** is the event this step is about. Its set is `Init | receive`, and nobody
  narrows it to one value: while the program runs, the runtime narrows it at each step to
  that step's event, and at the start to `Init`. So a handler's start and its updates are one
  `match`: start values go in an `Init =>` arm.
- **`events`** is every event the handler took, newest first, each with its `place`. Nobody
  narrows it, so it is the handler's **input**: Rust hands events into it, and an event sent
  inside the program to the handler goes into it. Nothing subscribes and nothing delivers.
  `Init` is not in it: nothing sent it, and `events.len` counts what happened.
- **`state`** is the handler before this event, and **`states`** the handler before each of
  its events ([Step by step](machines.md)). At `Init` there is none: an `Init =>` arm does not
  read `state`.
- **`sent`** is every event it sent ([Sending](senders.md)).

```graph
Typed: { id, text: Str };
Field: EventHandler: {
    receive: Typed,
    text:    match event { Init => "", t: Typed => t.text },
};
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
```

Each field has its own input. At each step `event` is the newest event, a `Typed`, and the
field's text is what it says; at the start it is `Init` and the text is empty. A kind written
alone in a pattern (`Init =>`) is matched as that set, as `_: Init =>` is; a name is given
only where the event's fields are read (`t: Typed => t.text`).

A `match event` with no `Init` arm has no value at the start, and a program that holds such a
handler does not start (checking it with `cargo graph lint` says so too). A handler that
writes no `receive` takes anything.

By hand (a test, a `check:`), a handler is given its events, newest first:
`(Field: { events: [Typed: { text: "Anna" }, Typed: { text: "Ann" }] }).text` is `"Anna"`.

An event that is not in what a handler takes (an `Increment` sent to a counter whose
`receive` is `OnClick`) is refused, with the error `E-EVENTS-REFUSED`.

## Only a handler takes events

**An `id` is identity only.** A value takes events only when it is narrowed by
`EventHandler`; a plain struct with an id and a list of events in it takes nothing, and an
event sent to it is the error `E-EVENTS-NOT-HANDLER`:

```text
Push: { id };
door: { id, pushes: [Push; _] };   // an id and a list: no input

app.handle(Push: { to: door })   → error[E-EVENTS-NOT-HANDLER]
```

What is sent to an `Entity` the program does not handle (`pager: Entity: { id }`, the
library's `files`, `clock` and `browser`) goes outside, to the host
([The outside world](the-outside-world.md)).

## Topics

A list of events made at a statement, which nobody narrows, is a **topic**: events sent to it
go in, and it may be read from any number of places.

```graph
Notice:  { id, text: Str };
notices: [Notice; _];                                   // a topic
log:     { lines: [n.text for n in notices[0..100]] };  // the newest hundred
```

Newest first makes "the newest hundred" a slice from the front. Rust hands a sensor's
readings into a topic the same way, `kitchen: [Reading; _];`: the host adds to a topic by its
name. A topic is a plain list: `log` reads it and takes no events. A handler that should take
a step for each event a topic gains has its `events` narrowed to that list
([Sending](senders.md)).
