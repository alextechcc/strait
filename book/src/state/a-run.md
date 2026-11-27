# A run

Rust starts a program with `App::new()`, which hands in the event `Start` (to the channel
`"start"`), and then hands it one event at a time with `app.handle(e)`. One handed-in event
and everything it causes is a **run**. The runtime does two things only: it delivers events,
and it runs `Watch`es ([Watching values](watching.md)).

1. The event handed in is appended to the log.
2. Each sender that handles it sends its `events_out`: appended in order, after everything
   already in the log, with `from` its id. Senders are taken in the order each is first
   reached: statements in written order, and within one, depth first. Each appended event
   is handled the same way in turn, so all answers to one event come before any answer to
   those answers.
3. When none is left, every watch compares its value with what it last saw; each that
   changed sends its `on_change`, in the order the watches are reached, and those are handled
   the same way, until nothing changes.
4. What is addressed to things outside the program is what `app.handle(e)` returns, in log
   order, each with its `from`.

Nothing is sent before an event: what a program sends when it starts answers `Start`.

## What a step sees

Every event has one place in the log. A step sees the program as it was just after the event
before its own: its own `before`, and every other thing with everything earlier in the log
already done. So a step may read anything, and the order of a sender's `events_out` means
something:

```graph
OnClick:   { id };
Increment: { id };
Clicked:   { id };
Report:    { id, count: Int };
screen:    Entity: { id };  // outside the program

counter: Receiver: { id, count: events_in.len };
panel: Receiver: Sender: {
    id,
    events_out: match events_in[-1] {
        _: OnClick => [Increment: { to: counter }, Clicked: { to: stats }],
        _          => [],
    },
};
stats: Receiver: Sender: {
    id,
    events_out: match events_in[-1] {
        _: Clicked => [Report: { to: screen, count: counter.count }],
        _          => [],
    },
};
```

```text
app.handle(OnClick: { to: panel })
  panel sends [Increment → counter, Clicked → stats]
  counter hears Increment: count 0 → 1
  stats hears Clicked, reads counter.count: 1     (Increment came earlier in the log)
  → [Report: { to: screen, count: 1 }]
```

With `[Clicked: { to: stats }, Increment: { to: counter }]` the report would say 0: the
`Increment` comes after it in the log. Views and watches are worked out after the whole run,
so they see every change the handed-in event caused. Nothing extra is stored: this is what
handling events one at a time does, as a JavaScript event loop or Erlang does. (As built,
what a sender sends is worked out so; a `Machine`'s kept field that reads another thing sees
it as it is after the whole run: [Not built yet](../limits/not-built-yet.md).)

## What a run costs

The evaluator's runtime (the web REPL, `cargo graph run`, the web demo) keeps one program for
the whole run: the log grows in it, and a handed-in event works out again only what follows
from what it changed. A thing that heard nothing new is the value it was; a part of a page
whose words did not change is the part it was, its HTML already written; a machine's
`before` is the value it was one step ago, so a step works out one step, not the history; and
a receiver's `events_in` walks only the events the log gained. What it keeps is what the
program still reads: the log, each thing as it is now, a machine's state one step back
(`states` further back is worked out again if read). Compiling the program again for each
event with the whole log gives the same answers, and is what the tests compare it with.

## A run that never ends

A thing that answers itself for ever (`events_out: [Ping]` on hearing a `Ping`) makes a run
with no end. The host sets a limit of events for one handed-in event (500 unless changed).
Past it the run stops, and `app.handle(e)` returns an error naming the event that caused it
(`E-EVENTS-LIMIT`): a bug in the program, not an event a program handles. (A cycle the
compiler can prove never ends is to be refused when building; [Not built
yet](../limits/not-built-yet.md).)
