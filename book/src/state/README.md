# State

A counter with a "+1" button and a "reset" button has to remember its number between
clicks. This chapter is about where that number lives.

## Why the language never holds it

A value in this language is what it was written as, for good. Inside one struct,
`{ count: count + 1 }` says "count is one more than itself", and nothing is, so it has no
value and does not build. There is no way to say "count, at the next click", and that is on
purpose: a program given the same inputs always gives the same outputs. That is what lets the
compiler work a program out ahead of time, and what makes every example below testable
without a browser.

So something outside the language has to remember. That is the **host**: the Rust crate the
program runs in. For pages it is `graph-html`. The host keeps the state, and when a button is
clicked it reads what the button holds, works out the new state with the program, keeps it,
and redraws what changed. The program only says what a click means. The host does the
remembering.

```rust
let app = graph_html::App::mount(page);   // the host takes over from here
```

## Four ways to say what a click means

People like different ways of doing this, so `graph-html` knows four. They are the same
counter each time. Each page of this chapter starts from these two lines:

```graph
Count: in 0..=999;     // the number kept: 0 to 999
tag Inc; tag Reset;    // the two things a button can ask for
```

Rust keeps the number in a fixed size, so it needs a largest value; this counter stops at
999. `[n + 1, 999].min` is the smaller of the two: one more, but never past 999.

Here is what the "+1" button holds in each way, and where the number shown comes from:

```graph
// 1. Fields: the button holds the new value of the field it changes
button & { body: "+1", onclick: { count: [^count + 1, 999].min } }

// 2. Reducer: the button holds a message; `update` says what it does
button & { body: "+1", onclick: Inc }
update: {
    was:     Count,
    message: Inc | Reset,
    now:     Count & match message {
        Inc   => [was + 1, 999].min,
        Reset => 0,
    },
}

// 3. Reducer, keeping the messages: the same, and the host keeps every message
keep_messages: true

// 4. Event log: the button holds an event; the count is a fact about all of them
button & { body: "+1", onclick: Inc }
count: events.len - since    // how many came after the last reset
```

| | The button holds | The host keeps | Read it for |
| --- | --- | --- | --- |
| [Fields](fields.md) | the new values | the component's fields | small, local state |
| [Reducers](reducers.md) | a message | the model (and, if asked, the messages) | logic, lists, tests; undo and replay |
| [Event log](event-log.md) | an event | every event, for good | facts about what happened |

[Choosing](choosing.md) says when to use which, and what lives in the language and what in
the host.

## Testing a run

Every page ends with a test of a run of clicks, worked out by the compiler. It is written
the same way each time:

```graph
check: (run & { update: counter.update, start: 0, messages: [Inc, Inc, Reset, Inc] }).now;
check: 1;
```

Two statements about one name both hold (`a: Int32; a: 3;`). So `check` is the result of
the run and is also 1. If the run gives anything else, `check` is nothing, and the program
does not build. No test runner is needed: a wrong answer stops the build.
