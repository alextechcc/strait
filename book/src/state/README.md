# State: events in, events out

A counter with a "+1" button has to remember its number between clicks. This chapter is
about where that number lives, and how a program hears and answers what happens. It follows
`DESIGN_EVENTS.md` ("Events In, Events Out").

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
Counter: EventHandler: { receive: None | OnClick, count: received.len };
counter: Counter: { id };
```

`Counter` is an `EventHandler`: a value that takes events, one step at a time. It writes
`receive`, the kinds of event it hears, and the library keeps `received`, every event it heard,
newest first. Nobody narrows `received`, and a field nobody narrows is its set; the event
runtime is a host that narrows it, to the events sent to the handler so far ([What arrives
while the program runs](../compile-and-run-time/what-arrives-while-the-program-runs.md)). So
`received` is the handler's **input**. `counter` is one particular counter, with an id of its
own ([Identity](../structs/identity.md)), and so with an input of its own; `count` is how many
events it has heard.

## The interface with Rust

Rust creates the app once, then hands it one event at a time, and the app answers with the
events it sends to the world outside it (a file to read, a page to patch, a client to
answer). Rust never reads the program's fields; it only carries out what it is sent.

| What | How it is written |
| --- | --- |
| hearing | an `EventHandler` writes `receive`, the kinds it hears; `received` is its **input**, every event it heard, newest first |
| a channel | a **topic**: a list of events made at a statement, read by whoever reads it |
| state | `history[1]`, the handler one event ago; `Recurrence` for a value step by step over any list |
| sending | `send`, what this step sends; `sent` is every event it sent, newest first |
| watching | `Changed: { of: value }` in `receive`: a step each time that value changed |
| the page | `BrowserPage`: an `EventHandler` that watches each part of its view and sends what changed |

You write `receive` and `send`; you read `received` and `sent`. Both lists only grow at the
front: nothing can drop or reorder an event. Nobody writes a global log, and only a value
narrowed by `EventHandler` takes events: an `id` alone is identity, not listening.

The pages of this chapter:

- [Handlers and topics](receivers.md): events, the handlers that hear them, and topics.
- [Sending: `send`](senders.md): what a step sends, where it goes, and rates.
- [Rows in a list](things-in-a-list.md): rows that each handle their own events.
- [Step by step: `history`](machines.md): a value defined from its own earlier values (a
  door), and `Recurrence` over any list (a filter).
- [Watching: `Changed`](watching.md): a step each time a value changed.
- [A run](a-run.md): one event handed in and everything it causes, in order.
- [The outside world](the-outside-world.md): files, the clock and clients: values outside the
  program, addressed by id like any value with an identity.
- [The page](the-page.md): a page that sends the browser only what changed.
- [In Rust](in-rust.md): the `App` the compiler makes.

A run of events is a value too, so a test gives a handler what it received by hand, newest
first, and states the result ([Step by step](machines.md) tests a door that way).

**Not built yet** ([Not built yet](../limits/not-built-yet.md)): elements of a page that hear
the browser's events through their own `receive`, `Host` declarations for a library's
runtime, and the generated Rust's typed `In` and `Outputs` are being built separately; the
page's handler fields (`onclick: Inc`) are today's way to hear a click.
