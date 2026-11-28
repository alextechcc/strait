# State: events in, events out

A counter with a "+1" button has to remember its number between clicks. This chapter is
about where that number lives, and how a program hears and answers what happens. It follows
`DESIGN_EVENTS.md` ("Events In, Events Out"); a fuller chapter comes with the generator and
the hosts moving to it.

## Why the language never holds it

A value in this language is what it was written as, for good. Inside one struct,
`{ count: count + 1 }` says "count is one more than itself", and nothing is, so it has no
value and does not build. There is no way to say "count, at the next click", and that is on
purpose: a program given the same inputs always gives the same outputs.

So the program does not change. What grows is what it is told. Everything that happens
arrives as an **event**, and the program is worked out again from every event so far: a
click counter's count *is* how many clicks it has heard.

```graph
OnClick: { id };
Counter: { steps: [OnClick; _], count: steps.len };
counter: Counter: { id };
```

`steps` is a list of events that nothing narrows. A field nobody narrows is its set; the
event runtime is a host that narrows such a list
([What arrives while the program runs](../compile-and-run-time/what-arrives-while-the-program-runs.md)).
On a thing the program makes (`counter`, a thing with an id of its
own, [Identity](../structs/identity.md)), such a list is its **input**: every event sent to
it, newest first. `count` is how many there have been.

## The interface with Rust

Rust creates the app once, then hands it one event at a time, and the app answers with the
events it sends to the world outside it (a file to read, a page to patch, a client to
answer). Rust never reads the program's fields; it only carries out what it is sent.

| What | How it is written |
| --- | --- |
| hearing | a list of events nobody narrows is an **input**: the thing's own events, newest first |
| a channel | a **topic**: a list of events made at a statement, read by whoever reads it |
| state | `Recurrence`: give it its `steps`, write the match; `history[1]` is the value one step ago |
| emitting | **pieces that say when an event is emitted**: `EventMapping`, `EventOnChange`, a view's `onclick` |
| the page | `view`; each part that can change asks for its own command |

Nobody writes a list of what they emit, and there is no global log.

The pages of this chapter:

- [Inputs and topics](receivers.md): events, where they go, and who reads them.
- [Sending: `EventMapping`](senders.md): the one piece that emits.
- [Things in a list](things-in-a-list.md): rows that each have their own input.
- [Recurrence](machines.md): a value defined step by step from its own earlier values (a
  door, a filter).
- [Watching values](watching.md): `EventOnChange`, built on `EventMapping` and `Recurrence`.
- [A run](a-run.md): one event handed in and everything it causes, in order.
- [The outside world](the-outside-world.md): files, the clock and clients, things addressed
  like any thing.
- [The page](the-page.md): a page that sends the browser only what changed.
- [In Rust](in-rust.md): the `App` the compiler makes.

A run of events is a value too, so a test gives the steps by hand and states the result
([Recurrence](machines.md) tests a door that way).
