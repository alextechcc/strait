# A run

A **run** is one handed-in event and everything it causes:

1. The handed-in event goes into the list it is sent to (a handler's `events`, or a
   topic), with its `place`.
2. Each handler whose `steps` gained it takes a step: `event` is that event, and what
   `send` is then is sent, into the handler or topic its `to` names, after the event that
   caused it. Each event sent is handled the same way in turn, a list in written order, so
   all answers to one event come before any answer to those answers.
3. Once the event and everything it caused are handled, the runtime looks at each value
   watched ([Watching](watching.md)), and adds a `Changed` to the `events` of each handler
   whose value changed; those steps, and what they send, are handled the same way, and the
   values are looked at again.
4. What is sent outside (to an `Entity` nobody handles, or with no `to` and no handler
   around the sender that takes it) is what
   `app.handle(e)` returns; the host sends its answers back into the input of whoever sent
   the request (`app.reply`).
5. Events that keep causing events past the host's limit for one handed-in event stop the
   run, and `handle` returns an error naming the event that started it (`E-EVENTS-LIMIT`).

**The first look.** When the app is made, each handler that has taken nothing looks once,
with `event` `Init`, and sends what `send` is then; each watched value is looked at for the
first time (`old: None`). A handler first met while the program runs (a row made by an
event) takes its first look then. This is how a program does something at the start: an
`Init =>` arm in its `send` (a page sends itself whole that way, [The page](the-page.md)).
`Init` is every handler's first event, its own: nothing sends it, and it is never in
`events`.

**Places** count the events that went inside, from 0: each handed-in event that goes into a
handler or topic, and each event sent inside, takes the next; an event sent outside takes
none.

**What a step sees**: the program as it was just after the event before its own, with its own
event newest in its input. A step may read anything.

**When a step happens: three rules.**
1. Only the runtime decides when: it hands events in.
2. A handler takes one step for each event its `steps` gains.
3. What should hold for a while is declared as a value, watched with `Changed`, and looked
   at once everything is handled.
