# Running is giving more

What running a program adds to compiling it. The example is `pace` from [Seeing what is left](README.md).

Running a program is the same as compiling it, with more known. Give `pace` its
inputs and what is left is smaller again:

```graph
given: pace: { distance: { amount: 12.5f64 }, taken: { amount: 0.25f64 } };
```

What is left of `given` is its value: a `speed` of 50 km/h. So there is no separate way to
debug a program. To see what a program does with some inputs, give it those inputs and
read what is left: as source, or as a graph.

In the graph, every step is a node, and a node can be **expanded** into the statements it
was worked out from, with what was known at that point filled in. Expanding `speed`
shows `distance / taken`; expanding that shows the `div` of `Quantity` with its arm
chosen; and so on back to the source. A node the compiler worked out, and a node the
running program worked out, expand the same way, because they are the same: a
statement that became known.
