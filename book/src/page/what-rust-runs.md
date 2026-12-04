# What Rust runs

The [reactive page case study](README.md) continued: the Rust that drives `page`.

```rust
let mut page = Page::new(PageInputs {
    users:    pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]),
    comments: pairs(&[("u2", "Nice <b>page</b>!"), ("u1", "Thanks."), ("u9", "Who am I?")]),
    selected: "u1".into(),
});
println!("{}", page.shown());
```

An `Html` reaches Rust as its `html`, the text it makes ([Rust](../rust/README.md)), so `page.shown()` is the page's
HTML, a `&str`, and `page.top()` the banner's, each worked out when it is first read. Each is written straight into one `String`, the
known tags and classes one text with holes, a name escaped as it is written.

```text
<main><header>Signed in as <span class="user">Ann</span></header><div class="body">
<aside class="profile">Profile: <span class="user">Ann</span></aside>
<ul class="comments"><li><span class="user">Bo</span>Nice &lt;b&gt;page&lt;/b&gt;!</li>
<li><span class="user">Ann</span>Thanks.</li><li><span class="user missing">u9</span>Who am I?</li></ul>
</div></main>
```

`update` forgets only what reads an input that changed, and a part is worked out again only
when it is read ([Rust](../rust/README.md)):

- Renaming `u3`, who wrote no comment and is not selected, forgets nothing.
- Renaming `u2`, who wrote a comment, forgets `talk` and `html`, not `top` or `side`.
- Selecting `u2` forgets `top`, `side` and `html`. The comments do not read `selected`,
  and are not worked out again.

What a browser is sent is found by comparing the part before and after, as its tree of
elements: `graph_html::patch::parse` reads an element's `html` back as that tree (an element
known there by its `id`; its `key` is not written out), and `diff` compares two. Selecting
`u2` changes one text of the banner, and that is all a browser showing the page is sent:

```rust
use graph_html::patch::{diff, parse};

let before = parse(page.top());
page.set_selected("u2");
let changes = diff(&before, &parse(page.top()));
// [{"command":"TextChange","at":[{"place":0},{"place":1},{"place":0}],"text":"Bo"}]
```

A reader that wants to know whether a part changed keeps what it read and compares, as the
comparison does: there is no flag to ask.

A command's `at` is the path from the place the part is shown in: the part's own element is
its first step (`{ place: 0 }`, as the `header` has no key), child 1 of the `header` is the
`span`, and its child 0 is the text ([Changing the page in place](changing-the-page-in-place.md)). `graph_html::patch::Rendered`
writes a tree straight into a formatter.
