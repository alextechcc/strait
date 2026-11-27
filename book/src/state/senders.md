# Senders

```graph
Sender: s: { events_out: [Event; _], handled: (Handling: { of: s }).handled };
```

A sender sends `events_out`, the events caused by the newest event it handles, each time it
handles one. It is written for the newest event only, most often as a `match` on
`events_in[-1]`, and is a list: one event, several, or none (`[]`). However often
`events_out` is worked out, it is sent once, for the event that caused it. What a sender
handles (`handled`) is every event it receives, or for a [Machine](machines.md) its steps.

`Sender` comes after `Receiver` (`Receiver: Sender:`): it says nothing of `events_in`, and
`:` may only say more.

## One event, or none

A panel that turns clicks into `Increment`s for a counter:

```graph
OnClick:   { id };
Increment: { id };
Counter:   Receiver: { count: [i for i: Increment in events_in].len };
counter:   Counter: { id };

Panel: Receiver: Sender: {
    target: Address,
    events_out: match events_in[-1] {
        _: OnClick => [Increment: { to: target }],
        _          => [],
    },
};
panel: Panel: { id, target: counter };
```

A click on the panel sends one `Increment` to the counter; anything else the panel hears
sends nothing. The kind does not know who hears it: the instance fills in `target`, an
ordinary field.

## Several, and back to the sender

An event sent with no `to` goes back to the thing that sent it. A doorbell that rings twice
for each press:

```graph
Press: { id };
Ding:  { id };
bell: Receiver: Sender: {
    id,
    dings:      [d for d: Ding in events_in].len,
    events_out: match events_in[-1] { _: Press => [Ding, Ding], _ => [] },
};
```

One `Press` sends the bell two `Ding`s, so `bell.dings` is 2. A thing never writes its own
address: it could not, since a thing that held itself would be a value without end. A
sender that leaves out `to` needs an id of its own to be sent back to; without one it does
not build ("give it `{ id }`").

## Passing it on

Sending one event to several places is a list made with `for`, and passing an event on is a
copy with a new `to`:

```graph
Reading: { id, value: Int32 };
Display: Receiver: { shown: events_in[-1].value ?? 0 };
kitchen: Display: { id };
hall:    Display: { id };

relay: Receiver: Sender: {
    listens_to: ["sensor"],
    events_out: match events_in[-1] {
        r: Reading => [{ ..r, to: screen } for screen in [kitchen, hall]],
        _          => [],
    },
};
```

A `Reading` sent to `"sensor"` reaches both displays. Since each event says its own `to`,
a `match` can also choose where each kind goes.

## Replies

The log keeps who sent each event (`from`), so an answer to a request goes back to whoever
asked, with no address written in the request: a file read by `files` comes back to the
thing that asked for it ([The outside world](the-outside-world.md)).
