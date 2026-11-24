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
let mut app = graph_html::App::new(source, "page")?; // the program, and what to show
let first = app.render();                           // the page's html and its tree of elements
let ops = app.handle(&event)?;                      // a click: what changes on the page
```

The browser sends each click back with the element's key, and the host finds what that
element holds in the page as it is now.

## Four ways to say what a click means

People like different ways of doing this, so `graph-html` knows four. A component says which
it uses by narrowing itself with one of three structs from `html.graph`:
`counter: Reducer: { … }`. Each of them has a field `state` (`"fields"`, `"reducer"` or
`"log"`), and that field is all the host looks at. A component with none of them keeps no
state; a click in it goes on to the component around it.

They are the same counter each time. Each page of this chapter starts from these two lines:

```graph
Count: 0..=999;     // the number kept: 0 to 999
tag Inc; tag Reset;    // the two things a button can ask for
```

Rust keeps the number in a fixed size, so it needs a largest value; this counter stops at
999. `[n + 1, 999].min` is the smaller of the two: one more, but never past 999.

Here is what the "+1" button holds in each way, and where the number shown comes from:

```graph
// 1. Fields: { … }: the button holds the new value of the field it changes
plus_1: button: { body: "+1", onclick: { count: [^count + 1, 999].min } };

// 2. Reducer: { … }: the button holds a message; `update` says what it does
plus_2: button: { body: "+1", onclick: Inc };
update: {
    was:     Count,
    message: Inc | Reset,
    now:     Count: match message {
        Inc   => [was + 1, 999].min,
        Reset => 0,
    },
};

// 3. Reducer, keeping the messages: the same, and the host keeps every message
keep_messages: true;

// 4. EventLog: { … }: the button holds an event; the count is a fact about all of them
plus_4: button: { body: "+1", onclick: Inc };
count: events.len - since;    // how many came after the last reset
```

| | The button holds | The host keeps | Read it for |
| --- | --- | --- | --- |
| [Fields](fields.md) | the new values | the component's fields | small, local state |
| [Reducers](reducers.md) | a message | the model (and, if asked, the messages) | logic, lists, tests; undo and replay |
| [Event log](event-log.md) | an event | every event, for good | facts about what happened |

[Choosing](choosing.md) says when to use which, and what lives in the language and what in
the host.

A handler that holds a text, `onclick: "dialog.showModal()"`, is still a plain HTML attribute
run by the browser. Only a handler that holds data (a struct, a tag or a list) goes to the
host.

## Testing a run

Every page ends with a test of a run of clicks, worked out by the compiler. It is written
the same way each time:

```graph
check: (run: { update: counter.update, start: 0, messages: [Inc, Inc, Reset, Inc] }).now;
check: 1;
```

Two statements about one name both hold (`a: Int32; a: 3;`). So `check` is the result of
the run and is also 1. If the run gives anything else, `check` is nothing, and the program
does not build. No test runner is needed: a wrong answer stops the build.
