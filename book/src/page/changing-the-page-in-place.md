# Changing the page in place

The [reactive page case study](README.md) continued: what a browser is sent when something changes.

A page in a browser should not be sent again each time something changes. What changed is
known twice over, and nothing new is needed to know it.

First, `update` forgets only what reads what changed, and a part is worked out again only
when it is read ([Rust](../rust/README.md)). A part of the page nothing reached is kept as it was.

Second, a part before an update and after it are two trees of elements, plain data, and
comparing them gives exactly what to change in the browser: this text, this attribute,
this child moved, put in or taken out. The tree is the page itself, the elements the
program wrote: the runtime that keeps state (`graph_html::App`, [State](../state/README.md)) keeps the tree it
walked, and Rust that `graph!` generates reads a part's `html` back as its tree. The Rust
side of the library does the comparing (`graph_html::patch::diff`) and a small script in
the page does what it says (`graph-patch.js`).

Two elements are **the same element** when they are of the same kind and known by the same
thing:

- An element with a `key` is known by it among its neighbours: `li: { key: item.id, … }`.
- An element with no `key` and an `id` is known by its `id`.
- An element with neither is known by its place: the third child is the third child.

So a list whose rows have keys can be put in another order, and each row in the browser is
moved, not written again: what was typed into it, its focus and its scrolling go with it. A
row with no key that changes places is, to the page, a row whose words changed. `key` is
for the page's own bookkeeping and is not written out; `id` is an attribute like any other,
which also names the element to the rest of the page. Keys need only differ among the
children of one element; `id`s differ in the whole page, as HTML asks.
