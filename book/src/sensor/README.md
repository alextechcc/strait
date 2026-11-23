# Case study: a sensor

This chapter is a second case study, like [Case study: units](../units/README.md): a small program for a machine that
reads a pressure sensor, written with nothing but the chapters [The idea](../getting-started/README.md) to [Rust](../rust/README.md) and the units library
of [Case study: units](../units/README.md). It lives with the examples (`crates/graph/examples/sensor/`), and runs with
`cargo run -p graph --example sensor`.

The machine has a 12-bit converter. At each settle, Rust gives the program the raw counts
it read since the last one. The program turns them into a pressure, smooths it, works out
how fast it changes, and writes a log line when the pressure crosses a limit, once for each
crossing.
