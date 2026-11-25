# What running needs

What the fixed shape of what is left decides about running.

What is left after compiling is fixed: the compiler knows every step, and what each step
reads. That decides how the program runs:

- **Knowing what changed needs nothing as the program runs.** Which outputs follow from
  which inputs is known when the program is compiled, so what `update` forgets ([Rust](../rust/README.md)) is fixed
  code, and a getter works out only the steps it reads. Nothing is recorded or looked up as the
  program runs to find it.
- **Recomputing only what changed is a choice, not a rule.** For a small program it may
  be cheaper to work everything out again at each read. The answer is the same either
  way.
- **Laziness is what the language means, not how it runs.** That a field nobody reads
  is never worked out is part of what a program says. As the program runs, most of it is
  ordinary branching: a `match` works out only the arm it takes.
