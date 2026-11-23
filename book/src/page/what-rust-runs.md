# What Rust runs

The [reactive page case study](README.md) continued: the Rust that drives `page`.

```rust
let mut page = Page::new(PageInputs {
    users:    pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]),
    comments: pairs(&[("u2", "Nice <b>page</b>!"), ("u1", "Thanks."), ("u9", "Who am I?")]),
    selected: "u1".into(),
});
let s = page.settle();
println!("{}", s.html());
```

An `Html` reaches Rust as the text it makes ([Rust](../rust/README.md)), so `s.html()` is the page's HTML,
a `&str`, and `s.top()` the banner's.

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
- Renaming `u2`, who wrote a comment, changes `talk` and `html`, not `top` or `side`.
- Selecting `u2` changes `top`, `side` and `html`. The comments do not read `selected`,
  and are not worked out again.

The nodes reach Rust as a list of the program's `Node` type. Selecting `u2` changes one text
of the banner, and that is all a browser showing the page is sent:

```rust
use graph_html::patch::diff;
graph_html::nodes!(Node, Attr);          // the program's nodes are the library's

let before = page.settled().top_nodes().clone();
page.set_selected("u2");
let s = page.settle();
if s.top_nodes_changed() {
    let ops = diff(before.as_slice(), s.top_nodes().as_slice());
    // [{"op":"text","path":[1,0],"text":"Bo"}]
}
```

A path is the positions to follow from the part's own element through child nodes: child 1
of the `header` is the `span`, and its child 0 is the text. `graph_html::patch::Rendered`
writes a list of nodes straight into a formatter, for the first time a page is sent.
