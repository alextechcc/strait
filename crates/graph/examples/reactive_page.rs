//! A reactive page: a component given its database once, with `&`, and passed down a tree of
//! views as an ordinary value (the program is `reactive_page/page.graph`, in the book's
//! notation).
//!
//! Rust gives the page its users, its comments and the selected user, and reads the HTML of
//! each part. `settle` works out only what reads what changed: renaming a user who wrote no
//! comment leaves the comment list as it was; selecting another user changes the header and
//! the sidebar, not the comments.
//!
//! Run it with `cargo run -p graph --example reactive_page`.

use graph::graph_std::VecList;

graph::graph! {
    include "examples/reactive_page/page.graph";
}

/// The page's nodes as graph-html's, to write them out with its renderer.
fn html_of(ns: &VecList<Node>) -> String {
    let nodes: Vec<graph_html::Node> = ns
        .iter()
        .map(|n| match n {
            Node::Open(o) => graph_html::Node::Open(graph_html::Open {
                kind: o.kind.to_string(),
                attrs: o
                    .attrs
                    .iter()
                    .map(|a| graph_html::Attr {
                        name: a.name.to_string(),
                        value: a.value.to_string(),
                    })
                    .collect(),
            }),
            Node::Text(t) => graph_html::Node::Text(graph_html::Text(t.words.to_string())),
            Node::Close(_) => graph_html::Node::Close(graph_html::Close),
        })
        .collect();
    graph_html::render(&nodes)
}

fn pairs(xs: &[(&str, &str)]) -> VecList<(String, String)> {
    VecList::from(
        xs.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect::<Vec<_>>(),
    )
}

fn changed(s: &PageSettled<'_>) -> String {
    let mut out = Vec::new();
    for (name, c) in [
        ("top", s.top_changed()),
        ("side", s.side_changed()),
        ("talk", s.talk_changed()),
        ("html", s.html_changed()),
    ] {
        if c {
            out.push(name);
        }
    }
    if out.is_empty() {
        "nothing".into()
    } else {
        out.join(", ")
    }
}

fn main() {
    let mut page = Page::new(PageInputs {
        users: pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]),
        comments: pairs(&[
            ("u2", "Nice <b>page</b>!"),
            ("u1", "Thanks."),
            ("u9", "Who am I?"),
        ]),
        selected: "u1".into(),
    });
    {
        let s = page.settle();
        println!("the page:\n{}\n", s.html());
    }

    // Cy wrote no comment: renaming Cy changes nothing that is shown
    page.set_users(pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cyrus")]));
    println!(
        "renamed u3 (no comments): changed {}",
        changed(&page.settle())
    );

    // Bo wrote a comment: the comment list changes, the header (Ann) does not
    page.set_users(pairs(&[("u1", "Ann"), ("u2", "Bob"), ("u3", "Cyrus")]));
    {
        let s = page.settle();
        println!("renamed u2 (wrote a comment): changed {}", changed(&s));
        println!("  comments: {}", s.talk());
    }

    // another user is selected: the header and the sidebar change, the comments do not
    page.set_selected("u2");
    let s = page.settle();
    println!("selected u2: changed {}", changed(&s));
    println!("  header: {}", s.top());
    println!("  header, from its nodes by graph-html: {}", html_of(s.top_nodes()));
    println!("\nthe page:\n{}", s.html());
}
