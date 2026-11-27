# Event log: facts about what happened

The host keeps one list of every event, in the order they happened, and adds each click's
event to its end. Nothing is ever worked out "at the next click". Instead the program states
facts about the list: "the count is how many `Inc`s came after the last `Reset`". The state
is not kept anywhere; it is read off the history each time.

## The counter

```graph
include "html.graph";
Inc:   tag;
Reset: tag;

counter: EventLog: {
    events: [Inc | Reset; _],
    resets: [at for [at, Reset] in events.enumerated],  // where each reset is
    // just after the last, or 0
    since: match resets { [] => 0, [.._, last] => last + 1 },
    count: events.len - since,  // how many came after
    view: div: {
        class: "counter",
        body: [
            span:   { body: f"{count}" },
            button: { key: "inc", body: "+1", onclick: Inc },
            button: { key: "reset", body: "reset", onclick: Reset },
        ],
    },
};

page: div: { id: "app", body: [counter: { key: "a" }, counter: { key: "b" }] };
```

This is `crates/graph/examples/state/event_log.graph`.

Read the three facts from the top:

- `events.enumerated` is each event with its position: `[[0, Inc], [1, Inc], [2, Reset], …]`.
  `[at for [at, Reset] in …]` keeps the positions of those that are `Reset`.
- `since` is the position just after the last reset, or 0 if there was none. The `match`
  takes `resets` apart: no resets, or some, the last of which is named `last`. The two arms
  cover every list, so the compiler takes the `match` as it is, for a list that arrives while
  the program runs too. (`[0, ..[at + 1 for at in resets]].max`, the largest of 0 and each
  reset's position plus one, says the same.)
- Everything from `since` on is an `Inc`, so `count` is how many events there are from there.

No largest value is needed: `count` is not kept, and it is never more than the length of the
list.

## Walking a list of events

Take the clicks +1, +1, reset, +1, +1. The host's list grows by one each time, and after
each click the facts are:

| Click | `events` | `resets` | `since` | `count` |
| --- | --- | --- | --- | --- |
| +1 | `[Inc]` | `[]` | 0 | 1 − 0 = 1 |
| +1 | `[Inc, Inc]` | `[]` | 0 | 2 − 0 = 2 |
| reset | `[Inc, Inc, Reset]` | `[2]` | 3 | 3 − 3 = 0 |
| +1 | `[Inc, Inc, Reset, Inc]` | `[2]` | 3 | 4 − 3 = 1 |
| +1 | `[Inc, Inc, Reset, Inc, Inc]` | `[2]` | 3 | 5 − 3 = 2 |

The page shows 2. Another fact costs one line, with nothing to update:
`total: [e for e: Inc in events].len;` is every "+1" ever pressed, resets or not (4 here).

## Two counters, one list

On a page with two counters, each event says which counter it is for, and each counter picks
out its own:

```graph
Side:  "left" | "right";
Event: { side: Side, did: Inc | Reset };

tally: Component: {
    side:   Side,
    events: [Event; _],
    mine:   [did for { side: ^side, did } in events],  // only this side's events
    count:  (counter: { events: mine }).count,
    view: div: {
        key: side,
        body: [
            p:      { body: f"{side}: {count}" },
            button: { body: "+1", onclick: { side, did: Inc } },
            button: { body: "reset", onclick: { side, did: Reset } },
        ],
    },
};

page: EventLog: {
    events: [Event; _],
    view: div: { body: [
        tally: { side: "left", events },
        tally: { side: "right", events },
    ] },
};
```

`{ side: ^side, did }` fits an event whose `side` is this tally's `side` (`^side`, the one
outside the pattern), and names its `did`. A tally's count is the counter's count, given only
its own events. A tally is a `Component` (an `Html` written as its `view`) but not an
`EventLog`, so its clicks go up to the page,
which appends them; `{ events }` hands each tally the page's list.

Take the clicks left +1, right +1, left +1, left reset, right +1:

| Click | Event appended | left's `mine` | left | right's `mine` | right |
| --- | --- | --- | --- | --- | --- |
| left +1 | `{ side: "left", did: Inc }` | `[Inc]` | 1 | `[]` | 0 |
| right +1 | `{ side: "right", did: Inc }` | `[Inc]` | 1 | `[Inc]` | 1 |
| left +1 | `{ side: "left", did: Inc }` | `[Inc, Inc]` | 2 | `[Inc]` | 1 |
| left reset | `{ side: "left", did: Reset }` | `[Inc, Inc, Reset]` | 0 | `[Inc]` | 1 |
| right +1 | `{ side: "right", did: Inc }` | `[Inc, Inc, Reset]` | 0 | `[Inc, Inc]` | 2 |

## A todo list

Rows are made by `Add` events, and a row is done when it was toggled an odd number of times:

```graph
Add:  tag;
Item: Add | { toggle: Nat };

todos: EventLog: {
    events: [Item; _],
    rows:   [n for [n, Add] in events.enumerated],  // a row is known by its Add
    view: div: { body: [
        button: { body: "add", onclick: Add },
        ul:     { body: [row: { id: n, events } for n in rows] },
    ] },
};

row: {
    id:     Nat,
    events: [Item; _],
    flips:  [e for e: { toggle: id } in events].len,  // this row's toggles
    done:   flips % 2 == 1,  // odd: the remainder after halving is 1
    view: li: {
        key: id,
        body: [
            f"task {id}",
            button: {
                body:    match done { true => "undo", false => "done" },
                onclick: { toggle: id },
            },
        ],
    },
};
```

`e: { toggle: id }` keeps an event that is a toggle of this row: what follows `:` in a
pattern is a set, written as anywhere else, so `id` there is the row's own `id`. A toggle for
a row that is not there is simply never counted.

## The cost

- **The list only grows.** Unlike [kept messages](reducers.md#keeping-the-messages), it can
  never be cut short, since the facts read all of it (`total` reads back to the first click).
  A counter clicked a million times holds a million events.
- **Each click reads the whole list again**, for every element that filters it: two tallies
  read it twice. A compiler could keep running results (the list only grows at its end, so
  `resets` only grows, and `count` moves by one), but the language does not promise it, and
  which facts it can keep cannot be told from reading them.
- It cannot run on a machine with no heap.

## For and against

- The most set-like: no model, no `update`; a fact is one line, and a new one needs no
  change elsewhere.
- A row owns its state by filtering, with no arm in a parent; an event for a row that is gone
  is ignored.
- Memory and work grow with every click (above).
- Facts where order matters (the count after the last reset) take more thought than an
  `update` arm.

## Testing a run

```graph
check: (counter: { events: [Inc, Inc, Reset, Inc, Inc] }).count;
check: 2;
```

A run is the program given a known list: the walk above, worked out by the compiler.
