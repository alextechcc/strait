# State: events in, events out

A counter with a "+1" button has to remember its number between clicks. This chapter is
about where that number lives, and how a program hears and answers what happens.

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
Counter: Receiver: { count: events_in.len };
counter: Counter: { id };
```

`Counter: Receiver:` opts the counter into receiving. `events_in` is every event sent to it,
oldest first, so `count` is how many there have been. `counter: Counter: { id }` makes one
counter, a thing with an id of its own ([Identity](../structs/identity.md)), so an event can
be sent to it.

## The interface with Rust

Rust creates the app once, then hands it one event at a time, and the app answers with the
events it sends to the world outside it (a file to read, a page to patch, a client to
answer). Rust never reads the program's fields; it only carries out what it is sent.

```rust
let (mut app, first) = App::new();                      // hands in `Start`; what launch sent
let out = app.handle(In::OnClick { to: To::Counter });  // one event; what it sent outside
```

**In is everything so far, because state needs the history. Out is only what the newest
event sends, because sending only ever needs now.**

| | receiving: handed to you | sending: written by you |
| --- | --- | --- |
| the piece | `Receiver` | `Sender` |
| where | `listens_to: [Address; _]`, chosen once | `to` on each event sent, chosen each time |
| the field | `events_in`: every event received, oldest first | `events_out`: what the newest event sends |
| when | as each event arrives | each time it handles an event |

Every piece is opted into with `:`, and each is one idea:

| Piece | Adds | One idea |
| --- | --- | --- |
| `Entity` | `id` | which thing ([Identity](../structs/identity.md)) |
| `Receiver` | `listens_to`, `events_in` | hears what is sent to it, and to what it listens to |
| `Sender` | `events_out` | sends the events the newest one causes |
| `Machine` | `on`, `event`, `before`, `states` | its value follows from the value before and one event |
| `Watch` | `value`, `on_change` | asks the runtime to send `on_change` each time `value` changes |
| `BrowserPage` | `view` | what is shown: it sends the browser what changed |

The pages of this chapter:

- [Receivers](receivers.md): events, addresses, the log, and who hears what.
- [Senders](senders.md): what a thing sends back, and where it goes.
- [Things in a list](things-in-a-list.md): rows that each hear their own events.
- [Machines](machines.md): a value that follows from itself one event earlier (a door, a
  filter, a thermostat).
- [Watching values](watching.md): `Watch` and `When`, what the runtime watches.
- [A run](a-run.md): one event handed in and everything it causes, in order.
- [The outside world](the-outside-world.md): files, the clock and clients, as things
  addressed like any thing.
- [The page](the-page.md): a page that sends the browser only what changed.
- [In Rust](in-rust.md): the `App` the compiler makes, which keeps only what its readers need.

A run of events is a value too, so a test gives a history by hand and states the result
([Machines](machines.md) tests a door that way).
