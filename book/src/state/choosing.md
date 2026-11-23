# Choosing

All four ways make the same counter. They differ in what a button holds, what the host
keeps, and what is easy to say.

## When to use which

| You have | Use | Why |
| --- | --- | --- |
| Small state only its own component touches: a panel open or shut, a checkbox, a count | [Fields](fields.md) | The least to write. The button says what happens. |
| Logic: several things a click can do, rules about what may follow what | [Reducer](reducers.md) | All of it is in one `update`, proved to stay in its set. |
| Lists that rows add to, change or remove from | [Reducer](reducers.md) | A message says which row; no button holds a whole new list. |
| Runs of clicks you want to test | [Reducer](reducers.md) | `run` folds a list of messages, worked out by the compiler. |
| A record of what was done: an audit, undo, replay, sending the clicks elsewhere | [Reducer with `keep_messages`](reducers.md#keeping-the-messages) | The same `update`; the host also keeps the list. |
| Questions about the history itself: "how many +1s in all", "toggled an odd number of times" | [Event log](event-log.md) | A fact is one line, and a new one changes nothing else. |
| A page served over a network, where clicks can arrive late | [Reducer](reducers.md) | A message stays right however late it arrives; a field answer does not. |

The ways mix on one page. The host gives a click to the nearest component around the button
that is a `Fields`, `Reducer` or `EventLog`; if that one refuses it (no `now` for the
message, an event not in its `events`' set), it goes on outward. So a page with one reducer can hold a component that keeps a panel open
with its own fields.

Start with the counter's own reducer when unsure: it is a few lines more than fields, and it
does not need rewriting when the state grows.

## What lives where

| The language says | The host does |
| --- | --- |
| which way a component keeps state (`Reducer & { … }`) | reads the field `state`, and nothing else |
| what the state can be (`Count`, `Model`) | keeps it between clicks, per component (by `key`, or by place); drops it when the key leaves |
| how the page looks for a state (`view`) | draws the page, and redraws only what changed |
| what a button holds (`onclick`) | reads it when the button is clicked, and finds its component |
| what a click does (the fields given, `update`, or the facts) | applies it: gives the fields, keeps `now`, or appends the event |
| where to start (`start`) | gives `start` the first time a component appears |
| whether to keep the messages (`keep_messages`) | keeps them, or drops each once it is folded in; `undo`, `replay` |
| tests of whole runs (`check`, `run`) | nothing: tests are worked out when compiling |

The language never remembers anything: each part above is a value that follows from its
inputs. Remembering, and the order clicks arrive in, are the host's, written once in Rust in
`graph-html` for every page.
