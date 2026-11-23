# What Rust runs

The [reactive page case study](README.md) continued: the Rust that drives `page`.

```rust
let mut page = Page::new(PageInputs {
    users:    pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]),
    comments: pairs(&[("u2", "Nice <b>page</b>!"), ("u1", "Thanks."), ("u9", "Who am I?")]),
    selected: "u1".into(),
});
let s = page.settle();
println!("{}", s.view());
```

An `Html` reaches Rust as its `html`, the text it makes ([Rust](../rust/README.md)), so `s.view()` is the page's
HTML, a `&str`, and `s.top()` the banner's. Each is written straight into one `String`, the
known tags and classes one text with holes, a name escaped as it is written.

```text
<main><header>Signed in as <span class="user">Ann</span></header><div class="body">
<aside class="profile">Profile: <span class="user">Ann</span></aside>
<ul class="comments"><li><span class="user">Bo</span>Nice &lt;b&gt;page&lt;/b&gt;!</li>
<li><span class="user">Ann</span>Thanks.</li><li><span class="user missing">u9</span>Who am I?</li></ul>
</div></main>
```

`settle` works out only what reads what changed, and each output says whether its value
changed ([Rust](../rust/README.md)):

- Renaming `u3`, who wrote no comment and is not selected, changes no output.
- Renaming `u2`, who wrote a comment, changes `talk` and `view`, not `top` or `side`.
- Selecting `u2` changes `top`, `side` and `view`. The comments do not read `selected`,
  and are not worked out again.

What a browser is sent is found by comparing the part before and after, as its tree of
elements: `graph_html::patch::parse` reads an element's `html` back as that tree (an element
known there by its `id`; its `key` is not written out), and `diff` compares two. Selecting
`u2` changes one text of the banner, and that is all a browser showing the page is sent:

```rust
use graph_html::patch::{diff, parse};

let before = parse(page.settled().top());
page.set_selected("u2");
let s = page.settle();
if s.top_changed() {
    let ops = diff(&before, &parse(s.top()));
    // [{"op":"text","path":[1,0],"text":"Bo"}]
}
```

A path is the positions to follow from the part's own element through child nodes: child 1
of the `header` is the `span`, and its child 0 is the text. `graph_html::patch::Rendered`
writes a tree straight into a formatter.
