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

One type handles events: `EventHandler`, written in the library. What a handler takes is said
once, where it is used: **the kinds its `match event`s name**. Nothing lists them a second
time. The library keeps the rest, in pairs: one for this step, one for every step so far.

```graph
// (its rates, `rates`, `rate` and `steps`, are on the next page)
Init: { id };
EventHandler: {
    events: [Event; _],
    event:  Init | in steps[0..1],
    sent: match [x for ["send", x] in self.fields] {
        []           => [],
        [many: List] => [..many, ..[x for s in states[0..1] for x in s.sent]],
        [None]       => [x for s in states[0..1] for x in s.sent],
        [one]        => [one, ..[x for s in states[0..1] for x in s.sent]],
    },
    states: [
        {
            ..self,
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

- **`event`** is the event this step is about: `Init` at the start, then one of the kinds the
  handler takes. It is written `Init | in steps[0..1]`: `Init`, or the newest of its steps,
  whose members are the kinds it takes. Nobody narrows it to one value: while the program runs,
  the runtime narrows it at each step to that step's event, and at the start to `Init`. So a
  handler's start and its updates are one `match`: start values go in an `Init =>` arm.
- **`events`** is every event the handler took, newest first, each with its `place`. Nobody
  narrows it, so it is the handler's **input**: Rust hands events into it, and an event sent
  inside the program to the handler goes into it. Nothing subscribes and nothing delivers.
  `Init` is not in it: nothing sent it, and `events.len` counts what happened.
- **`state`** is the handler before this event, and **`states`** the handler before each of
  its events ([Step by step](machines.md)). At `Init` there is none, `state` is `None`: an
  `Init =>` arm does not read `state`, and another arm reads `state.count` because the arm
  shows that `event` is not `Init`. Anything that reads it where it may be `None` matches it
  first, or reads `states[0..1]`, the step before or none, as `sent` does ([Values that may be
  missing](../library/values-that-may-be-missing.md));
  `states[k]` with `k` above 0 may be `None` in any arm, and is matched before it is read.
- **`sent`** is every event it sent ([Sending](senders.md)).

```graph
Typed: { id, text: Str };
Field: EventHandler: { text: match event { Init => "", t: Typed => t.text } };
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
```

Each field has its own input. Its `match event` names `Typed`, so a field takes `Typed`s. At
each step `event` is the newest event, a `Typed`, and the field's text is what it says; at the
start it is `Init` and the text is empty. A kind written alone in a pattern (`Init =>`) is
matched as that set, as `_: Init =>` is; a name is given only where the event's fields are read
(`t: Typed => t.text`).

**What a handler takes is what its arms name.** Each arm of a `match event` names a set: a
kind (`Click`), a kind narrowed (`k: KeyDown: { key: "Enter" }` takes only those keys, so the
others need not even leave the browser), a choice of kinds (`e: Push | Lock => …`), or a value
watched (`c: Changed: { watched: too_hot }`, [Watching values](watching.md)). `_` and `Init` name
nothing it takes. With several `match event`s, it takes what they name together; each must
still have an arm for every event it takes (`_ => state.label`), as any `match` must.

```graph
Click: { id };
Reset: { id };
Clicks: EventHandler: { count: match event {
    Init  => 0,
    Click => state.count + 1,
    Reset => 0,
} };
// takes Click | Reset: what Rust hands it, and what can be sent to it
clicks: Clicks: { id };
```

A bare name in a `match event` is always read, never made: one that names no kind of event
does not build (`E-EVENT-KIND`), since a misspelt kind (`Rest =>`) would otherwise be a new
name taking every event. Write `_` for every other event, and `e: Click` to name the event of
a kind.

**A handler that reads its events without matching them** (a count, a walk of its events)
names them by narrowing its `event`, still in one place (its event at the start, `Init`, is
in the set; what it takes is the rest):

```graph
OnClick: { id };
Counter: EventHandler: { event: Init | OnClick, count: events.len };
counter: Counter: { id };
```

That set without `Init` is then what it takes, and a `match event` it also writes names kinds
of that set (an arm that names another does not build). The list `events` stays the list of
what it took: writing what it takes as the set of that list (`events: [OnClick; _]`) does not
build (`E-EVENTS-LIST`), and the help shows `event: Init | OnClick`. One that steps over another list (`events: alarms`, [Sending](senders.md))
takes what that list holds.

A `match event` with no `Init` arm has no value at the start, and a program that holds such a
handler does not start (checking it with `cargo graph lint` says so too). A handler whose arms
name no kind, and whose `event` is narrowed to none but `Init`, takes nothing.

By hand (a test, a `check:`), a handler is given its events, newest first:
`(Field: { events: [Typed: { text: "Anna" }, Typed: { text: "Ann" }] }).text` is `"Anna"`.

An event that is not in what a handler takes (an `Increment` sent to a counter whose `event`
is `Init | OnClick`) is refused, with the error `E-EVENTS-REFUSED`.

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
