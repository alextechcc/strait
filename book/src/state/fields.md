# Fields: the button names what it changes

A component that is `Fields & { … }` keeps its own fields as its state. A button holds, as its `onclick`, a struct with some
of those fields and their new values. When it is clicked, the host gives those fields to the
component the button is in, keeps them, and redraws. Fields the button does not name stay as
they were. A component says how it starts with `start`, and the host keeps each component's
fields apart by its `key` (a component with no `key` is known by its place on the page). When
a key leaves the page, its fields are dropped.

## The counter

```graph
include "html.graph";
Count: in 0..=999;

counter: Fields & {
    count: Count,
    start: { count: 0 },
    view:  div & { class: "counter", body: [
        span   & { body: f"{count}" },
        // inside these braces `count` is the new count; `^count` is the count now
        button & {
            key:     "inc",
            body:    "+1",
            onclick: { count: [^count + 1, 999].min },
        },
        button & { key: "reset", body: "reset", onclick: { count: 0 } },
    ] },
};

page: div & { id: "app", body: [
    counter & { key: "a" },
    counter & { key: "b" },
] };
```

This is `crates/graph/examples/state/fields.graph`, which `graph-html`'s tests run. Two
counters on one page are told apart by their `key`.

`onclick: { count: … }` is a new struct, and inside its braces `count` means *its own*
field: the new count being written. So `{ count: count + 1 }` would say "the new count is one
more than the new count", which has no value and does not build. `^count` is the next `count`
outwards, the one the braces hide: the counter's count as it is now. Read `^` as "the one
outside".

## What a click does

The page is drawn from the state, so the button always holds the answer for the state it was
drawn from:

| Click | The button held | `count` after | The "+1" button now holds |
| --- | --- | --- | --- |
| (start) | | 0 | `{ count: 1 }` |
| +1 | `{ count: 1 }` | 1 | `{ count: 2 }` |
| +1 | `{ count: 2 }` | 2 | `{ count: 3 }` |
| reset | `{ count: 0 }` | 0 | `{ count: 1 }` |

**Late clicks.** `graph-html` does not trust what the browser drew. The browser sends only
which element was clicked, and the host reads that element's `onclick` from the page as it is
*now*. So two quick clicks on "+1" at 2 give 3, then 4. An answer goes stale only when a host
sends the answer itself back, worked out when the page was drawn (a page that puts
`{ count: 3 }` into the HTML and posts it back). Then both clicks say 3, and the count
stops at 3. The cure is **compare-and-set**: the button also says what it was drawn from,
and the host refuses the click unless every field there is still the same:

```graph
button & {
    body:    "+1",
    onclick: { count: [^count + 1, 999].min, was: { count: ^^count } },
}
```

Inside `was`'s braces, `count` is `was`'s own field and `^count` is the new count of the
`onclick` around it, so the count now is `^^count`, two out. `was` is not given to the
component; it is only compared. A [reducer](reducers.md) needs
none of this: a message says "add one", which is right however late it arrives.

## A todo list

Each row keeps its own `done`. The list keeps only its texts, and its "add" button names the
new list:

```graph
todos: Fields & {
    items: [Str; _],
    start: { items: [] },
    view:  div & { body: [
        button & {
            body:    "add",
            onclick: { items: [..^items, f"task {^items.len + 1}"] },
        },
        ul & { body: [todo_row & { key: t, text: t } for t in items] },
    ] },
};

todo_row: Fields & {
    key:   Str,
    text:  Str,
    done:  Bool,
    start: { done: false },
    view:  li & { body: [
        text,
        button & {
            body:    match done { true => "undo", false => "done" },
            onclick: { done: not ^done },
        },
    ] },
};
```

A click on a row's button goes to that row, found by its `key`. The list never hears of it.

## For and against

- The least to write: no messages, no `update`. The button says what happens where it stands.
- State is local. A row has its own fields; the parent only places it.
- A button holds an answer, not a request: a host that sends answers back needs `was` (above).
- A list change is a whole new list in the button, once per button that changes the list.
- Forgetting `^` on the field being set does not build. But reading *another* field the same
  button sets gives its new value, silently: in `{ items: [..^items, draft], draft: "" }`,
  `draft` is `""`.
- No one place lists what can happen, so a run of clicks is clumsy to test.

## Testing a run

One click is ordinary narrowing: give the counter a count, read what a button holds. A run
of three clicks feeds each answer into the next:

```graph
// one click, worked out when compiling: the "+1" of a counter at 41 holds 42
check: (counter & { count: 41 }).view.body[1].onclick.count;
check: 42;

// a run of three clicks, each answer given to the next: +1, +1, reset
one:    (counter & { count: 0 }).view.body[1].onclick.count;     // +1
two:    (counter & { count: one }).view.body[1].onclick.count;   // +1
three:  (counter & { count: two }).view.body[2].onclick.count;   // reset
clicks: [one, two, three];
clicks: [1, 2, 0];
```

The buttons are picked out by their place in the `div` (`body[1]` is "+1"), which is the
clumsy part.
