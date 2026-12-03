# Watching: `Changed`

What should hold for a while is declared as a plain value, and a handler that cares about it
watches it. The library has one kind of event for that:

```graph
Changed: { id, watched: _, old: _, new: _ };
```

A handler watches a value by naming a `Changed` with `watched` narrowed in an arm of its
`match event`: `Changed: { watched: room.value > 30, new: true } => …`. That is what it
takes, as any kind an arm names is ([A value that handles events](receivers.md)). Once an
event and everything it caused are handled ([A run](a-run.md)), the runtime looks at each
value watched, and when it differs from what it was at the last look, it adds `Changed: {
watched, old, new }` to that handler's `events`: `old` is what the value was, `new` what
it is. The first look is when the app is made (or when the handler is first met, a row
made while the program runs), and there was nothing before it, so it has `old: None`.
Which changes matter are the rest of the arms' patterns:

```graph
TooHot: { id };
Cooled: { id };
pager:  Entity: { id };

alarm: EventHandler: {
    id,
    send: match event {
        Changed: { watched: room.value > 30, new: true } => TooHot: { to: pager },
        Changed: { watched: room.value > 30, new: false } => Cooled: { to: pager },
        _ => None,
    },
};
too_hot: EventHandler: {
    id,
    send: match event {
        Changed: { watched: room.value > 30, old: false, new: true } => TooHot: {
            to: pager,
        },
        _ => None,
    },
};

DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
notices:   [DoorMoved; _];
door_log: EventHandler: {
    id,
    send: match event {
        c: Changed: { watched: front_door.status } => DoorMoved: {
            to:  notices,
            old: c.old,
            new: c.new,
        },
        Init => None,
    },
};
```

`room.value > 30` is a plain value and knows nothing about sending; the handlers watch it.
`alarm` sends at the start, where the room is not hot: the first look is a change from
nothing to `false`. `too_hot` sends only as the value goes from `false` to `true`, so nothing
at the start (`old` is `None` there). `door_log` writes every move of the front door into a
topic, the first look too: a change from nothing to `Closed`.

What a watcher's `event` may be is `Init` and the changes of the value it watches: a step's
`Changed` has `watched` and `new` in that value's set, and `old` in it or `None`. So `door_log`'s
two arms, one for the changes of the door's status and one for `Init`, cover its `event`, and
`c.old` is a `Closed | Open | Locked | None`. A step's `Changed` is about the value as it was at
that step, not as it is now, so in an arm the `watched` of a watch says which value is watched and
is no test of the change: the arm takes every change of that value, and tests the other fields
it narrows (`new: true`). A handler that watches two values tells their changes apart by a
field each watch narrows (`Changed: { watched: a, which: "a" }`), which comes with each
change; two watches told apart by nothing do not build (`E-EVENT-KIND`).

**This is all the runtime provides for watching: a step when a watched value
changed.** It finds what is watched by structure, a `Changed` with `watched` narrowed
among the kinds a handler takes, never by names. Everything else (which changes matter,
what is sent) is written in the program. A watcher has an input, so it needs an `id` of
its own, as any handler that is sent events does.

- **Once everything is handled.** Two events in one run that change a value and change it
  again make one `Changed`, from what it was before the run to what it is after; a value
  that changes and changes back makes none.
- **Its own events and a value's changes together**: an arm for each, `Tick => …` beside
  `Changed: { watched: garage.status, new: Open } => …` ([The outside world](the-outside-world.md)).
- **A watcher that reads its changes without matching them** (a log of every change) names
  the watch as the set of its `events`: `events: [Changed: { watched: room.value }; _]`.
- **More of the change**: other fields the subscription narrows come with each `Changed`
  (the page watches each of its parts with an `at` saying where it is,
  [The page](the-page.md)).

## A change inside a handler

A handler that sends as its own value changes watches nothing: `send` compares the handler
one step ago with the handler now.

```graph
SetTarget:   { id, celsius: Int32 };
Temperature: { id, celsius: Int32 };

Thermostat: EventHandler: {
    temp: match event {
        r: Temperature => r.celsius,
        Init           => 20,
        _              => state.temp,
    },
    target: match event {
        t: SetTarget => t.celsius,
        Init         => 20,
        _            => state.target,
    },
    hot: temp > 30,
    send: match state {
        None => None,
        before => match [before.hot, hot] {
            [false, true] => TooHot: { to: pager },
            [true, false] => Cooled: { to: pager },
            _             => None,
        },
    },
};
hall: Thermostat: { id };
```

Each field keeps what it was (`state`) unless the event is the one it is about. `send`
sends `TooHot` as the hall goes over 30 degrees and `Cooled` as it comes back; at `Init`
there is no handler one step ago (`state` is `None`, matched before it is read), and nothing
is sent.
