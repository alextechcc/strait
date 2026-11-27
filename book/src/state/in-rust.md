# In Rust

A program on events becomes one Rust type, `App`, with `App::new()` and
`app.handle(e)`, one `enum In` of what can be handed in and one `enum Out` of what is sent
outside. It keeps only what its readers need, updated in place:

- a count (`events_in.len`) keeps a number, stepped by one;
- a field read only through `events_in[-1]` keeps nothing;
- a `Machine` keeps its state, and steps it with the definition's `match`;
- a watch keeps the value it last saw.

An event whose receiver is known when compiling is not a value at run time: the panel's
`Increment: { to: counter }` is a direct update of the count inside `handle`, and a door's
`Push` is a call of its step. For the counter and panel of [Receivers and
senders](receivers-and-senders.md), with a watch that shows the count outside:

```rust
pub enum To { Counter, Panel, Shown, Topic(String) }
pub enum In { OnClick { to: To }, Increment { to: To }, /* … */ }
pub enum Out { Show { count: i64 } }

pub struct App { counter_count: i64, shown_watch: Option<i64> }

impl App {
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let mut out = Vec::new();
        match event {
            In::OnClick { to: To::Counter } | In::Increment { to: To::Counter } /* … */ => {
                self.counter_count += 1
            }
            // the panel answers a click with `Increment: { to: counter }`
            In::OnClick { to: To::Panel } => self.counter_count += 1,
            _ => {}
        }
        if self.shown_watch != Some(self.counter_count) {
            self.shown_watch = Some(self.counter_count);
            out.push(Out::Show { count: self.counter_count });
        }
        out
    }
}
```

These are hand-written targets (`crates/graph-codegen/tests/targets/events_counter.rs` and
`events_door.rs`), each checked event by event against the runtime the REPL uses; the
generator does not write them yet ([Not built yet](../limits/not-built-yet.md)).
