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
let (mut app, first) = App::new();              // hands in `Start`; what was sent at launch
let out = app.handle(In::OnClick { to: To::Counter }); // one event; what it sent outside
```

**In is everything so far, because state needs the history. Out is only what the newest
event sends, because sending only ever needs now.**

| | receiving: handed to you | sending: written by you |
| --- | --- | --- |
| the piece | `Receiver` | `Sender` |
| where | `listens_to: [Address; _]`, chosen once | `to` on each event sent, chosen each time |
| the field | `events_in`: every event received, oldest first | `events_out`: what the newest event sends |
| when | as each event arrives | each time it handles an event: each one received, or a machine's each step |

The pages of this chapter:

- [Receivers and senders](receivers-and-senders.md): events, addresses, the log, who hears
  what, and what a thing sends back.
- [Machines](machines.md): a value that follows from itself one event earlier (a door, a
  filter).
- [Watching values](watching.md): what the runtime watches after each event (`Watch`,
  `When`), and the order a run handles events in.
- [The outside world](the-outside-world.md): files, the clock, the browser and clients, as
  things addressed like any thing.
- [In Rust](in-rust.md): the `App` the compiler makes, which keeps only what its readers need.

## Testing a run

A run of events is a value too, so a test is written by giving the history by hand. A
`Machine`'s kind holds the logic and an instance opts into receiving, so the kind can be
given its `events_in` directly:

```graph
Push:   { id };
Lock:   { id };
Unlock: { id };
Closed: id;
Open:   id;
Locked: id;

Door: Machine: {
    on: [Push, Lock, Unlock],
    { state: Closed | Open | Locked }: match [before.state, event] {
        [_, Init]        => { state: Closed },
        [Closed, Push]   => { state: Open },
        [Open, Push]     => { state: Closed },
        [Closed, Lock]   => { state: Locked },
        [Locked, Unlock] => { state: Closed },
        _                => before,
    },
};

check: (Door: { events_in: [Push, Push, Lock] }).state;
check: Locked;
```

Two statements about one name both hold, so `check` is the result of the run and is also
`Locked`. If the run gives anything else, `check` is nothing, and the program does not
build. [Machines](machines.md) explains the door.
