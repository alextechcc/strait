# Changing the page in place

The [reactive page case study](README.md) continued: what a browser is sent when something changes.

A page in a browser is not sent again each time something changes. It is sent **commands**
that change it where it changed: put this in, take that out, move this row, this text now
says that. The commands are the page's interface with the host. The HTML library declares
them (`html.graph`), a `Patch` carries a list of them to the browser, and a small script in
the page carries them out in order (`graph-patch.js`). Nothing about pages is in the
runtime: what the commands are, and which ones a change asks for, is written in the
language.

## Where a command acts

Each command says where it acts, its `at`: the steps from the place the page is shown in
down to one node, each step naming the node among its neighbours.

- `{ key: k }` names an element by what it is known by: its `key`
  (`li: { key: f"todo-{n}", … }`), else its `id`.
- `{ place: n }` names any node by its place among its neighbours, 0 the first.

The page itself is the first step, so `[{ place: 0 }, { place: 1 }]` is the second node
inside a page that has no `key`. Two elements are **the same element** when they are of the
same kind and known by the same key or id, and an element with neither a `key` nor an `id` is
known by its place: the third child is the third child. So a list whose rows have keys can
be put in another order, and each row in the browser is moved, not written again: what was
typed into it, its focus and its scrolling go with it. A row with no key that changes places
is, to the page, a row whose words changed. `key` is page data the program makes from a
handle it has (a todo's number, a product's code): what the page's diff matches a row by, not
the value's identity. It is not written out as an attribute; `id` is an attribute like any other, which also names the
element to the rest of the page. Keys need only differ among the children of one element;
`id`s differ in the whole page, as HTML asks.

## The commands

The library's own lines (a test checks that `html.graph` has each of them as written):

```graph
Path: [{ key: _ } | { place: Nat }; _];

Insertion:       { id, at: Path, html: Str | Shown };
Removal:         { id, at: Path };
Move:            { id, at: Path, place: Nat };
TextChange:      { id, at: Path, text: Str };
AttributeChange: { id, at: Path, name: Str, value: Str | Bool };
FadeOut:         { id, at: Path, ms: Nat };
ClassAddition:   { id, at: Path, name: Str };
DelayedRemoval:  { id, at: Path, ms: Nat };

Command: Insertion | Removal | Move | TextChange | AttributeChange | FadeOut
    | ClassAddition | DelayedRemoval;
Patch:   { id, changes: [Command; _] };
```

`Insertion` puts in an element, a text or any `Html` (`Shown` is what an `inner` reads of
one): its `at` is the element it goes in, then the place it takes there. `Move` takes the
node at `at` out and puts it back at `place` among its neighbours: the node itself moves. An
`AttributeChange`'s `name` is the attribute's as HTML writes it (`hx-post`), and its value
is what HTML writes: a text, `true` for an attribute written alone (`disabled`), `false` for
one that is not there. The last three are for an element that leaves (below). Each command
is read against the page as the commands before it left it, and a `Patch`'s commands are
carried out together.

## What the commands mean: `Diff`

The meaning of a page's commands is plain: the page after an event compared with the page
before. `Diff` is that comparison, written in the library: `(Diff: { from, to }).changes`
is the commands that turn the page `from` into the page `to`. From `[]`, no page, it is one
`Insertion` of the whole page:

```graph
// not in the example: what `Diff` gives
first: (Diff: { from: [], to: p: { inner: "Hi" } }).changes;
// [Insertion: { at: [{ place: 0 }], html: p: { inner: "Hi" } }]

clicked: (Diff: {
    from: button: { inner: ["Clicked ", 1] },
    to:   button: { inner: ["Clicked ", 2] },
}).changes;
// [TextChange: { at: [{ place: 0 }, { place: 0 }], text: "Clicked 2" }]

reordered: (Diff: {
    from: ul: { inner: [li: { key: 1, inner: "a" }, li: { key: 2, inner: "b" }] },
    to:   ul: { inner: [li: { key: 2, inner: "b" }, li: { key: 1, inner: "A" }] },
}).changes;
// [Move: { at: [{ place: 0 }, { key: 2 }], place: 0 },
//  TextChange: { at: [{ place: 0 }, { key: 1 }, { place: 0 }], text: "A" }]

added: (Diff: {
    from: ul: { inner: [li: { inner: "b" }, li: { inner: "c" }] },
    to:   ul: { inner: [li: { inner: "a" }, li: { inner: "b" }, li: { inner: "c" }] },
}).changes;
// [Insertion: { at: [{ place: 0 }, { place: 0 }], html: li: { inner: "a" } }]
```

It walks the two pages as a browser holds them: texts side by side are one text node, an
empty text is none, and a number is its text; a component is the element it narrows. Inside each
element it first takes out every element known by a key that the new page does not have,
then walks the children from the front: the node wanted at each place is the one there, or
an element known by its key moved there, or it is put in (in place of the node there, when
there are no fewer nodes than are wanted and that one is known by no key); what is left over
at the end is taken out. Between nodes known by no key that write other HTML, a member added
or gone is found as a list's is: the wanted node is put in before the one there when more
nodes are wanted than are there and the ones there are the last ones wanted (or the one
there is wanted later and the wanted one is none of those after it, unless the node after the
one there writes what is wanted after the wanted one), and the one there is taken out in the
opposite case. So a line added at the top of a log is one `Insertion`, not a `TextChange` of
every line below it, and of two buttons that showed `0`, the first now showing `1` is a
`TextChange` of its text: the button after it is as it was, so the first changed where it
is. An element with finished HTML inside it (`Html: f"…"`) is compared
as the text it writes, and put in again when that changed, since finished HTML is a text
whose elements are not taken apart.

## Each part asks for its own command

Comparing the whole page after every event is slow, and a comparison cannot say
"fade this row out". So, as Svelte and Solid do, each part of a page that can change asks
for exactly the command it needs, given its value before (`old`) and now (`new`) and where
it is (`at`):

| A part of the page | The library piece | What it asks for |
| --- | --- | --- |
| a text (one text node) | `text_changes` | `TextChange`; `Insertion` or `Removal` when it was or is now empty |
| an attribute (`checked: done`) | `attribute_change` | one `AttributeChange` when what HTML writes of it changed |
| lines: rows of one kind known by no key, each holding texts only (what a plain `for` over texts makes) | `inside_changes` | what is inside their element, as `Diff` walks it: one `Insertion` for a member added, one `Removal` for a member gone, a member changed in place |
| a keyed list of rows (an `OrderedMap`) | `keyed_changes` | from `ListChanges` of its keys: each row gone leaves by its `on_removed`, each moved row is moved, each new one is put in |

```graph
// not in the example: what the parts ask for
count_text: (text_changes: {
    at:  [{ place: 0 }, { place: 0 }],
    old: "Clicked 1",
    new: "Clicked 2",
}).changes;
// [TextChange: { at: [{ place: 0 }, { place: 0 }], text: "Clicked 2" }]

ticked: (attribute_change: {
    at:    [{ place: 0 }],
    field: "checked",
    old:   false,
    new:   true,
}).changes;
// [AttributeChange: { at: [{ place: 0 }], name: "checked", value: true }]

was_rows: OrderedMap: { pairs: [
    [1, li: { inner: "milk" }],
    [2, li: { inner: "eggs" }],
    [3, li: { inner: "tea" }],
] };
now_rows: OrderedMap: { pairs: [
    [3, li: { inner: "tea" }],
    [2, li: { inner: "eggs" }],
    [4, li: { inner: "jam" }],
] };
rows_changed: (keyed_changes: {
    at:     [{ place: 0 }],
    before: 0,
    old:    was_rows,
    new:    now_rows,
}).changes;
// [Removal: { at: [{ place: 0 }, { key: 1 }] },
//  Move: { at: [{ place: 0 }, { key: 3 }], place: 0 },
//  Insertion: { at: [{ place: 0 }, { place: 2 }], html: li: { key: 4, inner: "jam" } }]
```

A keyed list's rows are shown with their keys: `ul: { inner: keyed_rows: { rows } }` gives each
row the key it has in the map, so the page and the commands name each row the same way. In an
`inner` a `keyed_rows` is its rows, side by side; on a page that runs on events (`BrowserPage`,
[The page](../state/the-page.md)) it is one part, watched whole, which asks `keyed_changes`.
`before` is how many other nodes come before the rows in their element. A row that stays and
changed inside asks for its own commands, as any other part does. The first time a part is
asked, `old` is `None` and it asks for nothing: the page's first `Insertion` put it in. A row
that is a value with an identity (an element that handles events, with an id of its own)
stays the same row, known by the key, so a click on it goes to it.

On a page, what is inside an element that holds elements each known by a key (or one text,
or nothing) is watched as one part as well, and asks `inside_changes`, which is `Diff` over
those nodes: elements that leave go by their `on_removed`, those that moved are moved, new
ones are put in, and one that stays and changed inside is changed in place.

What changed between two lists is one library piece, `ListChanges`, shared with anything
else that follows a list (a timer for each member of a list of what should be running):

```graph
// not in the example: the prelude's `ListChanges`
changes:      ListChanges: { old: ["a", "b", "c", "d"], new: ["d", "a", "c", "e"] };
what_changed: [changes.added, changes.removed, changes.moved];  // [["e"], ["b"], ["d"]]
```

`moved` is what a walk from the front moves: where the members both lists keep first differ,
the one the new list wants there is moved to it, and so on.

**The meaning stays the whole page.** The parts' commands are a faster way to the same page:
a test (`crates/graph-html/tests/commands.rs`) carries out, for many pairs of pages, both
what the parts ask for and what `Diff` gives, and checks that each gives the new page.

## When an element leaves: `on_removed`

An element leaves with `Removal` unless it says otherwise. Its `on_removed` is a command, or
a list of them carried out in order, that is sent instead when it leaves; its `at` is filled
in with the element's own:

```graph
// not in the example: three rows and how each leaves
plain:  li: { key: 1, inner: "milk" };  // leaves with Removal
fading: li: { key: 2, on_removed: FadeOut: { ms: 200 }, inner: "eggs" };  // fades out
styled: li: {
    key:        3,
    on_removed: [ClassAddition: { name: "fading" }, DelayedRemoval: { ms: 200 }],
    inner:       "tea",
};
leaving: (Diff: {
    from: ul: { inner: [plain, fading, styled] },
    to:   ul: { inner: [plain] },
}).changes;
// [FadeOut: { at: [{ place: 0 }, { key: 2 }], ms: 200 },
//  ClassAddition: { at: [{ place: 0 }, { key: 3 }], name: "fading" },
//  DelayedRemoval: { at: [{ place: 0 }, { key: 3 }], ms: 200 }]
```

The library reads the hook by matching on the element, `match node { { on_removed: hook } =>
hook, _ => Removal }`, so an element that has no `on_removed` falls to `_`. `Element` states
its shape with a condition, `(match e { { on_removed: hook } => hook is Hook, _ => true }):
true`, where `Hook` is `Command | [Command; _]`, so `li: { on_removed: 3 }` does not build.
(Whether it could instead declare `on_removed: Hook | None` is open question 95, [Waiting on
an open question](../limits/waiting-on-an-open-question.md).) `on_removed` is not an
attribute and is not written out, like `key`. It is not an event either, and
nothing in the runtime knows of it: it is a field the library reads when an element leaves,
in `Diff` and in a keyed list alike.

From the first `FadeOut` or `DelayedRemoval` on, the element **has left**: it is still seen
while it goes, but no later command finds it and it holds no place. So a row taken out and
put back at once (the same key) does not meet the one fading, as in Svelte and Vue, and the
places of the rows after it count without it. In a list of commands, `ClassAddition` comes
before the `DelayedRemoval`, while the element can still be found.

## In the browser and in Rust

The host sends each command as JSON, and `graph-patch.js` carries it out:
`{"command":"TextChange","at":[{"place":0},{"place":0}],"text":"Clicked 2"}`. What it puts
in is written with its keys (`<li data-key="4">jam</li>`), so that a later command's path
finds them; that is the only place a key is written. In Rust the commands are
`graph_html::patch::Command`, and `graph_html::commands::read` reads those a program works
out. `graph_html::patch::diff` is `Diff` written again in Rust for a page held as a tree
(for Rust that `graph!` generates, whose `html` is read back as its tree); a test checks
that the two give the same commands for many pairs of pages. It does not read `on_removed`.

**Clicks.** No attribute of an element runs a script: an element that takes the browser's
events is an `EventHandler` whose `match event` names them, and is written with its address
(`data-at`), so the browser knows it listens. `graph-patch.js` reports an event by the path,
from the place the page is shown in, of the nearest such element around where it happened
(the same steps a command's `at` has), with the event's name and the value of the element it
happened on. The host (`graph_html::run`) finds the element in the page as it is now and hands
the library's event (`Click`, `KeyDown`, …) to the nearest value around it, the element itself
first, that takes it ([The page](../state/the-page.md)).
