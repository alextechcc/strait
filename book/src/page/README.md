# Case study: a reactive page

This chapter is a case study, like [Case study: units](../units/README.md): a page of a web application written with
nothing but the chapters [The idea](../getting-started/README.md) to [The library](../library/README.md) and run from Rust as [Rust](../rust/README.md) says. It lives with the
examples (`crates/graph/examples/reactive_page`).

The page shows who is signed in, a profile, and a list of comments. Each of them shows a
user's name, and the names are in a database that Rust gives. The point of the example is
how the database reaches the places that show a name: it is given once, near the top, and
what is passed down the page is a component that has its database already.
