# Inputs and topics

## Events and where they go

An **event** is a value carrying the id of its kind:

```graph
Event: { id: Id };
```

`OnClick: { id }` is a kind of event with nothing else in it; `Typed: { id, text: Str }`
carries the text typed. Sent, an event also says where it goes, in its `to`:
`Increment: { to: counter }`. Arriving, it is given its `place` in the whole run, which never
changes.

Where an event goes is an **address**: a thing (into its input), or a list of events itself.

```graph
Address: Entity | [Event; _];
```

## Inputs

A list of events that nothing narrows, on a thing the program makes, is that thing's
**input**: every event sent to it, newest first, each with its `place`. Rust hands events into
inputs, and events sent inside the program go into the input of the thing they are sent to.
Nothing subscribes and nothing delivers.

```graph
Typed: { id, text: Str };
Field: { steps: [Typed; _], text: match steps { [t, ..] => t.text, [] => "" } };
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
```

Each field has its own input. `[t, ..]` is the newest event and the rest; `[]` is no event
yet.

A thing with two such lists is sent to by naming the list: `to: door.pushes`
(`OPEN_QUESTIONS.md` 102). An event that does not fit an input's list (an `Increment` sent to
a counter whose input is `[OnClick; _]`) is refused, with the error `E-EVENTS-REFUSED`.

## Topics

A list of events made at a statement is a **topic**: events sent to it go in, and any number
of things read it.

```graph
Notice:  { id, text: Str };
notices: [Notice; _];                                   // a topic
log:     { lines: [n.text for n in notices[0..100]] };  // the newest hundred
```

Newest first makes "the newest hundred" a slice from the front. Rust hands a sensor's
readings into a topic the same way: `kitchen: [Reading; _];`.
