# A run

A **run** is one handed-in event and everything it causes:

1. The handed-in event goes into its input, with its `place`.
2. Each `EventMapping` whose `each` gained it emits its `send`, if any: into the input or topic its `to`
   says, after the event that caused it. Pieces are taken in the order they are first reached
   (statements in written order, depth first); each event emitted is handled the same way in
   turn, so all answers to one event come before any answer to those answers.
3. At the end, when some event went inside, the runtime adds a `RunDone` to `runs`, which is
   how `EventOnChange`s look; what they emit starts a new run, which ends with another
   `RunDone`.
4. What is sent to the outside world's things is what `app.handle(e)` returns; the host sends
   its answers back to whoever sent the request.
5. Events that keep causing events past the host's limit for one handed-in event stop the
   run, and `handle` returns an error naming the event that started it (`E-EVENTS-LIMIT`).

Places count the events that go inside: `Start` is 0, its run's `RunDone` 1, then each
handed-in event and each event sent inside takes the next; an event sent outside takes none.

**What a step sees**: the program as it was just after the event before its own, with its own
event newest in its input. A step may read anything.

**When things happen: three rules.**
1. Only the runtime decides when: it hands events in.
2. An `EventMapping` answers each new event in its `each`, once.
3. What should hold for a while is declared as a value and looked at after each run
   (`EventOnChange`).
