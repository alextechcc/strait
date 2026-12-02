# Handlers and topics

How a program hears what happens: events, the handlers that take them, and topics, lists of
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
what it hears, as a set: `None`, which it is before any event, and the kinds of event
(`receive: None | SetTarget | Reading`). The library keeps the rest:

```graph
// (its rates, `rates`, `rate` and `steps`, are on the next page)
EventHandler: h: {
    received: [Event; _],
    receive:  _,
    sent: match [x for "send": x in h] {
        []           => [],
        [many: List] => [..many, ..(history[1].sent ?? [])],
        [None]       => history[1].sent ?? [],
        [one]        => [one, ..(history[1].sent ?? [])],
    },
    history: [
        {
            ..h,
            steps:    ^steps[k..],
            received: match rates { [[], [], []] => ^steps[k..], _ => ^received },
        }
        for k in 0..steps.len + 1
    ],
};
```

- **`received`** is every event the handler heard, newest first, each with its `place`. Nobody
  narrows it, so it is the handler's **input**: Rust hands events into it, and an event sent
  inside the program to the handler goes into it. Nothing subscribes and nothing delivers.
- **`receive`** is what it hears. Nobody narrows it to one value, so it is its set, what the
  handler writes. While the program runs, the runtime narrows it at each step to the event the
  step is about, and before any event to `None`, so start values go in a `None =>` arm.
- **`sent`** is every event it sent ([Sending](senders.md)), and **`history[1]`** the handler
  one event ago ([Step by step](machines.md)).

```graph
Typed: { id, text: Str };
Field: EventHandler: {
    receive: None | Typed,
    text:    match receive { t: Typed => t.text, None => "" },
};
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
```

Each field has its own input. At each step `receive` is the newest event, a `Typed`, and the
field's text is what it says; before any, it is `None` and the text is empty.

**`None` is written, as any member of the set is.** Narrowing only makes a set smaller, so
`receive: Typed` would leave `None` out: such a field has no value before its first event, and
a program that holds one does not start (checking it with `cargo graph lint` says so too):

```text
Field: EventHandler: { receive: Typed, text: match receive { t: Typed => t.text } };
name:  Field: { id };
error[E-NEVER]: `name.receive` has no value: before its first event `receive` is `None`, and the thing hears `Typed`, which leaves it out: write `receive: None | Typed` to give it a value then, and say it in a `None =>` arm
```

It is the same with `send`, which is an event or `None`: the set says what the field may be,
`None` among the rest. A handler that writes no `receive` hears anything, `None` with it.

By hand (a test, a `check:`), a handler is given what it received, newest first:
`(Field: { received: [Typed: { text: "Anna" }, Typed: { text: "Ann" }] }).text` is `"Anna"`.

An event that is not in what a handler hears (an `Increment` sent to a counter whose `receive`
is `None | OnClick`) is refused, with the error `E-EVENTS-REFUSED`.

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
a step for each event a topic gains has its `received` narrowed to that list
([Sending](senders.md)).
