//! The reactive page (`examples/reactive_page/page.graph`): a component given its database
//! once, with `&`, passed down a tree of views; run from Rust, it recomputes only what reads
//! what changed, and nothing it leaves for run time could have been worked out while
//! compiling.

use graph::graph_std::VecList;

graph::graph! {
    include "examples/reactive_page/page.graph";
}

// The page's nodes are nodes of the HTML library: graph-html writes them out and finds
// what changed between two lists of them, where they are.
graph_html::nodes!(Node, Attr);

fn html_of(ns: &VecList<Node>) -> String {
    graph_html::patch::Rendered(ns.as_slice()).to_string()
}

fn pairs(xs: &[(&str, &str)]) -> VecList<(String, String)> {
    VecList::from(
        xs.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect::<Vec<_>>(),
    )
}

fn page() -> Page {
    Page::new(PageInputs {
        users: pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cy")]),
        comments: pairs(&[
            ("u2", "Nice <b>page</b>!"),
            ("u1", "Thanks."),
            ("u9", "Who am I?"),
        ]),
        selected: "u1".into(),
    })
}

#[test]
fn the_page_shows_each_user_by_name() {
    let mut p = page();
    let s = p.settle();
    assert_eq!(
        s.top(),
        "<header>Signed in as <span class=\"user\">Ann</span></header>"
    );
    assert_eq!(
        s.side(),
        "<aside class=\"profile\">Profile: <span class=\"user\">Ann</span></aside>"
    );
    // each comment's author looked up by id; an unknown id is shown as it is; text escaped
    assert_eq!(
        s.talk(),
        "<ul class=\"comments\">\
         <li><span class=\"user\">Bo</span>Nice &lt;b&gt;page&lt;/b&gt;!</li>\
         <li><span class=\"user\">Ann</span>Thanks.</li>\
         <li><span class=\"user missing\">u9</span>Who am I?</li></ul>"
    );
    assert!(s.html().starts_with("<main><header>"));
    // the header and the sidebar as lists of nodes, written out by graph-html's renderer: the
    // same HTML
    assert_eq!(html_of(s.top_nodes()), *s.top());
    assert_eq!(html_of(s.side_nodes()), *s.side());
}

#[test]
fn settle_recomputes_only_what_reads_what_changed() {
    let mut p = page();
    p.settle();
    // a user with no comment and not selected: nothing shown changes
    p.set_users(pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cyrus")]));
    {
        let s = p.settle();
        assert!(!s.top_changed() && !s.side_changed() && !s.talk_changed() && !s.html_changed());
    }
    // the author of a comment: the comments change, the header does not
    p.set_users(pairs(&[("u1", "Ann"), ("u2", "Bob"), ("u3", "Cyrus")]));
    {
        let s = p.settle();
        assert!(s.talk_changed() && s.html_changed());
        assert!(!s.top_changed() && !s.side_changed());
        assert!(s.talk().contains("Bob"));
    }
    // another user selected: the header and the sidebar change, the comments do not
    p.set_selected("u2");
    let s = p.settle();
    assert!(s.top_changed() && s.side_changed() && s.html_changed());
    assert!(!s.talk_changed());
    assert!(s.top().contains("Bob"));
}

#[test]
fn rule1_the_users_are_kept_as_the_map_the_page_reads() {
    let mut p = page();
    p.settle();
    // the same users in another order, one given twice: the same map, nothing to do
    p.set_users(pairs(&[
        ("u3", "Cy"),
        ("u2", "Bo"),
        ("u1", "Ann"),
        ("u2", "Bo"),
    ]));
    assert!(!p.is_stale());
    p.set_users(pairs(&[("u1", "Ann")]));
    assert!(p.is_stale());
    assert!(p.settle().talk().contains("user missing\">u2<"));
}

#[test]
fn rule4_a_new_name_reaches_only_what_shows_that_user() {
    let mut p = page();
    p.settle();
    // `u3` is neither selected nor the author of a comment: nothing to do
    p.set_users(pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cyrus")]));
    assert!(!p.is_stale());
    // `u2` wrote a comment: the comments only
    p.set_users(pairs(&[("u1", "Ann"), ("u2", "Bob"), ("u3", "Cyrus")]));
    assert!(p.is_stale());
    let s = p.settle();
    assert!(s.talk_changed() && !s.top_changed() && !s.top_nodes_changed());
}

#[test]
fn an_id_given_twice_with_two_names_leaves_nobody_known() {
    let mut p = page();
    p.set_users(pairs(&[("u1", "Ann"), ("u1", "Annie")]));
    let s = p.settle();
    assert!(s.top().contains("user missing"));
}

#[test]
fn nothing_left_for_run_time_could_have_been_worked_out_while_compiling() {
    // the page as `reactive_page.rs` reads it, its `include`s relative to its file
    let src = "include \"examples/reactive_page/page.graph\";";
    let steps = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let ts: proc_macro2::TokenStream = src.parse().expect("tokens");
            graph_codegen::constant_steps(ts).expect("builds")
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(steps, Vec::<String>::new());
}

/// A borrowed output borrows the struct, not the view: it outlives the view it came from
/// (`fn top(self) -> &'a str`; with `&self` this was E0716, a temporary dropped while
/// borrowed).
#[test]
fn an_output_outlives_the_view() {
    let mut p = page();
    let top = p.settle().top();
    assert!(top.contains("Ann"), "{top}");
    // and two views' outputs at once
    let (nodes, html) = (p.settled().top_nodes(), p.settled().html());
    assert_eq!(nodes.len(), 6);
    assert!(html.starts_with("<main><header>"), "{html}");
}

/// The page in a browser is changed where it changed: the nodes of a part before and after a
/// settle give the ops (`graph_html::patch::diff`), and a part nothing reached is not looked
/// at.
#[test]
fn a_settle_gives_the_ops_that_change_the_page_in_place() {
    use graph_html::patch::{diff, Dom, Op};
    let mut p = page();
    let before = p.settle().top_nodes().clone();
    // nothing shown changed: the settle says so, and there is nothing to compare
    p.set_users(pairs(&[("u1", "Ann"), ("u2", "Bo"), ("u3", "Cyrus")]));
    assert!(!p.settle().top_nodes_changed());
    // another user: one text of the header changes, and that is the one op
    p.set_selected("u2");
    let s = p.settle();
    assert!(s.top_nodes_changed());
    let ops = diff(before.as_slice(), s.top_nodes().as_slice());
    assert_eq!(ops, [Op::Text { path: vec![1, 0], text: "Bo".into() }]);
    // done to the page as it was, the ops give the page as it is
    let mut shown = Dom::of(before.as_slice());
    shown.apply(&ops);
    assert_eq!(shown, Dom::of(s.top_nodes().as_slice()));
    // a user nobody knows: the class of the `span` and its text, two ops
    let known = s.top_nodes().clone();
    p.set_selected("u9");
    let s = p.settle();
    assert_eq!(
        diff(known.as_slice(), s.top_nodes().as_slice()),
        [
            Op::SetAttr { path: vec![1], name: "class".into(), value: "user missing".into() },
            Op::Text { path: vec![1, 0], text: "u9".into() },
        ]
    );
    // the same page again: no ops
    assert_eq!(diff(s.top_nodes().as_slice(), s.top_nodes().as_slice()), []);
}
