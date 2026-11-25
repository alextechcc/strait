//! A card made of the HTML library's elements and daisyUI components
//! (`examples/components/card.graph`, book section 15), run from Rust: the components leave
//! nothing behind but one text with holes, the card's `html`.

graph::graph! {
    include "examples/components/card.graph";
}

use graph_html::patch::{diff, parse, Dom, Node, Op, Rendered};

fn card() -> ProfileCard {
    ProfileCard::new(ProfileCardInputs { name: "Ann <ann@example.com>".into(), unread: Unread::new(3).unwrap(), online: true })
}

#[test]
fn the_card_is_written_with_its_classes_and_its_name_escaped() {
    let c = card();
    assert_eq!(
        c.view(),
        "<div class=\"card bg-base-100 shadow-sm\" id=\"profile\"><div class=\"card-body\">\
         <h2 class=\"card-title\">Profile</h2><p class=\"font-bold\">Ann &lt;ann@example.com&gt;</p>\
         <p>Unread: <span class=\"badge badge-primary\">3</span></p>\
         <span class=\"badge badge-success\">online</span><div class=\"card-actions justify-end\">\
         <button class=\"btn btn-primary btn-sm\" hx-post=\"/message\" hx-swap=\"none\">Message</button></div></div></div>"
    );
    // read back as its tree of elements and written out by the Rust side: the same page
    assert_eq!(Rendered(&parse(c.view())).to_string(), c.view());
}

#[test]
fn the_card_is_known_by_its_id() {
    let c = card();
    let tree = parse(c.view());
    let Node::El { kind, key, children, .. } = &tree[0] else { panic!("an element") };
    assert_eq!((kind.as_ref(), key.as_ref()), ("div", "profile"));
    // an element with no `id` is known by its place
    let Node::El { key, .. } = &children[0] else { panic!("an element") };
    assert_eq!(key, "");
}

#[test]
fn a_change_gives_the_ops_that_change_the_card_in_place() {
    let mut c = card();
    let before = parse(c.view());
    // one number: one text
    c.set_unread(Unread::new(4).unwrap());
    let now = parse(c.view());
    let ops = diff(&before, &now);
    assert_eq!(ops, [Op::Text { path: vec![0, 2, 1, 0], text: "4".into() }]);
    let mut shown = Dom::of(&before);
    shown.apply(&ops);
    assert_eq!(shown, Dom::of(&now));
    // a class that arrives and the words beside it: an attribute and a text
    c.set_online(false);
    assert_eq!(
        diff(&now, &parse(c.view())),
        [
            Op::SetAttr { path: vec![0, 3], name: "class".into(), value: "badge badge-ghost".into() },
            Op::Text { path: vec![0, 3, 0], text: "away".into() },
        ]
    );
}

#[test]
fn an_unread_count_below_zero_is_refused() {
    let e = Unread::new(-1).unwrap_err();
    assert_eq!(e, Unread::REFUSAL);
    assert_eq!(e.set, "unread");
    assert!(Unread::new(0).is_ok());
}

/// A Bool attribute given by Rust (`checked: done`): written when it is `true`, left out
/// when `false`, as the evaluator writes it (`crates/graph-html/tests/html_graph.rs`).
mod ticked {
    graph::graph! {
        include "../graph-html/html.graph";
        tick: { done: Bool,
            page:  (input: { type_: "checkbox", checked: done }).html,
            boxed: { ..checkbox, checked: done }.view.html,
        };
        export tick;
    }
}

#[test]
fn a_bool_attribute_given_by_rust_is_written_when_true() {
    use ticked::*;
    let mut t = Tick::new(TickInputs { done: true });
    assert_eq!(t.page(), "<input checked type=\"checkbox\">");
    assert_eq!(t.boxed(), "<input checked class=\"checkbox\" name=\"\" type=\"checkbox\">");
    t.set_done(false);
    assert_eq!(t.page(), "<input type=\"checkbox\">");
    assert_eq!(t.boxed(), "<input class=\"checkbox\" name=\"\" type=\"checkbox\">");
}
