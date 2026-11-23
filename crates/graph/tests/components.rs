//! A card made of the HTML library's elements and daisyUI components
//! (`examples/components/card.graph`, book section 15), run from Rust: the components leave
//! nothing behind but one text with holes, and a list of nodes whose known ones are constants.

graph::graph! {
    include "examples/components/card.graph";
}

graph_html::nodes!(Node, Attr);

use graph_html::patch::{diff, Dom, Op, Rendered};

fn card() -> ProfileCard {
    ProfileCard::new(ProfileCardInputs { name: "Ann <ann@example.com>".into(), unread: 3, online: true }).unwrap()
}

#[test]
fn the_card_is_written_with_its_classes_and_its_name_escaped() {
    let mut c = card();
    let s = c.settle();
    assert_eq!(
        s.html(),
        "<div class=\"card bg-base-100 shadow-sm\" id=\"profile\"><div class=\"card-body\">\
         <h2 class=\"card-title\">Profile</h2><p class=\"font-bold\">Ann &lt;ann@example.com&gt;</p>\
         <p>Unread: <span class=\"badge badge-primary\">3</span></p>\
         <span class=\"badge badge-success\">online</span><div class=\"card-actions justify-end\">\
         <button class=\"btn btn-primary btn-sm\" hx-post=\"/message\" hx-swap=\"none\">Message</button></div></div></div>"
    );
    // the nodes written out by the Rust side are the same page as the program's own text
    assert_eq!(Rendered(s.nodes().as_slice()).to_string(), s.html());
}

#[test]
fn the_card_is_known_by_its_id() {
    let mut c = card();
    let s = c.settle();
    let Node::Open(root) = &s.nodes().as_slice()[0] else { panic!("an element") };
    assert_eq!((root.kind.as_ref(), root.key.as_ref()), ("div", "profile"));
    // an element with no `key` and no `id` is known by its place
    let Node::Open(body) = &s.nodes().as_slice()[1] else { panic!("an element") };
    assert_eq!(body.key, "");
}

#[test]
fn a_settle_gives_the_ops_that_change_the_card_in_place() {
    let mut c = card();
    let before = c.settle().nodes().clone();
    // nothing given: nothing changed, and nothing to compare
    assert!(!c.settle().nodes_changed());
    // one number: one text
    c.set_unread(4).unwrap();
    let s = c.settle();
    assert!(s.nodes_changed());
    let ops = diff(before.as_slice(), s.nodes().as_slice());
    assert_eq!(ops, [Op::Text { path: vec![0, 2, 1, 0], text: "4".into() }]);
    let mut shown = Dom::of(before.as_slice());
    shown.apply(&ops);
    assert_eq!(shown, Dom::of(s.nodes().as_slice()));
    // a class that arrives and the words beside it: an attribute and a text
    let before = s.nodes().clone();
    c.set_online(false);
    let s = c.settle();
    assert_eq!(
        diff(before.as_slice(), s.nodes().as_slice()),
        [
            Op::SetAttr { path: vec![0, 3], name: "class".into(), value: "badge badge-ghost".into() },
            Op::Text { path: vec![0, 3, 0], text: "away".into() },
        ]
    );
}

#[test]
fn an_unread_count_below_zero_is_refused() {
    let mut c = card();
    assert_eq!(c.set_unread(-1), Err(ProfileCard::UNREAD_NOT_UINT32));
    assert!(!c.is_stale());
}
