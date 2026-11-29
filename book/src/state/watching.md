# Watching: `Changed`

What should hold for a while is declared as a plain value, and a handler that cares about it
watches it. The library has one kind of event for that:

```graph
Changed: { id, of: _, old: _, new: _ };
```

A handler watches a value by putting a `Changed` with `of` narrowed into its `receive`:
`receive: None | (Changed: { of: room.value > 30 })`. Once an event and everything it caused are
handled ([A run](a-run.md)), the runtime looks at each value watched, and when it differs
from what it was at the last look, it adds `Changed: { of, old, new }` to that handler's
`received`: `old` is what the value was, `new` what it is. The first look is when the app is
made (or when the handler is first met, a row made while the program runs), and there was
nothing before it, so it has `old: None`. Which changes matter are patterns in `send`:

```graph
TooHot: { id };
Cooled: { id };
pager:  Entity: { id };

alarm: EventHandler: {
    id,
    receive: None | (Changed: { of: room.value > 30 }),
    send: match receive {
        Changed: { new: true }  => TooHot: { to: pager },
        Changed: { new: false } => Cooled: { to: pager },
        _                       => None,
    },
};
too_hot: EventHandler: {
    id,
    receive: None | (Changed: { of: room.value > 30 }),
    send: match receive {
        Changed: { old: false, new: true } => TooHot: { to: pager },
        _ => None,
    },
};

DoorMoved: { id, old: Closed | Open | Locked | None, new: Closed | Open | Locked };
notices:   [DoorMoved; _];
door_log: EventHandler: {
    id,
    receive: None | (Changed: { of: front_door.state }),
    send: match receive {
        c: Changed => DoorMoved: { to: notices, old: c.old, new: c.new },
        None       => None,
    },
};
```

`room.value > 30` is a plain value and knows nothing about sending; the handlers watch it.
`alarm` sends at the start, where the room is not hot: the first look is a change from
nothing to `false`. `too_hot` sends only as the value goes from `false` to `true`, so nothing
at the start (`old` is `None` there). `door_log` writes every move of the front door into a
topic, the first look too: a change from nothing to `Closed`.

What a watcher hears is `None` and the changes of the value it watches: a step's `Changed` has
`of` and `new` in that value's set, and `old` in it or `None`. So `door_log`'s two arms, one for
a `Changed` and one for `None`, cover its `receive`, and `c.old` is a `Closed | Open | Locked |
None`. (A step's `Changed` is about the value as it was at that step, not as it is now: it is
not the `Changed` written in `receive`, whose `of` is the value now.)

**This is the one thing the runtime provides for watching: a step when a watched value
changed.** It finds what is watched by structure, a `Changed` with `of` narrowed in a
`receive`, never by names. Everything else (which changes matter, what is sent) is written
in the program. A watcher has an input, so it needs an `id` of its own, as any handler that
is sent events does.

- **Once everything is handled.** Two events in one run that change a value and change it
  again make one `Changed`, from what it was before the run to what it is after; a value
  that changes and changes back makes none.
- **Its own events and a value's changes together**: a union in `receive`. A `|` binds less
  tightly than a narrowing, so `A | Changed: { … }` reads as `(A | Changed): { … }`: write
  the parentheses, `receive: None | Tick | (Changed: { of: garage.state })`
  ([The outside world](the-outside-world.md)).
- **More of the change**: other fields the subscription narrows come with each `Changed`
  (the page watches each of its parts with an `at` saying where it is,
  [The page](the-page.md)).

## A change inside a thing

A handler that sends as its own value changes watches nothing: `send` compares the thing one
step ago with the thing now.

```graph
SetTarget:   { id, celsius: Int32 };
Temperature: { id, celsius: Int32 };

Thermostat: EventHandler: {
    receive: None | SetTarget | Temperature,
    temp: match receive {
        r: Temperature => r.celsius,
        None           => 20,
        _              => history[1].temp,
    },
    target: match receive {
        t: SetTarget => t.celsius,
        None         => 20,
        _            => history[1].target,
    },
    hot: temp > 30,
    send: match [history[1].hot, hot] {
        [false, true] => TooHot: { to: pager },
        [true, false] => Cooled: { to: pager },
        _             => None,
    },
};
hall: Thermostat: { id };
```

Each field keeps what it was (`history[1]`) unless the event is the one it is about. `send`
sends `TooHot` as the hall goes over 30 degrees and `Cooled` as it comes back; before any
event there is no thing one step ago, and nothing is sent.
