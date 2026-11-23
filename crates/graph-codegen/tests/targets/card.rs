//! Target for the card of components (`crates/graph/examples/components/card.graph`, book
//! section 15, "Components and styles").
//!
//! The program writes a daisyUI card as structs: a `card` with a `badge` and a `btn` in it.
//! Every element, attribute and class of it is known, so none of that is left: `html` is
//! one `format!` text with the three values that arrive written into it (the name escaped
//! as it is written, in one pass), and `nodes` is the same card as a flat list whose known
//! nodes are constants. What changed on a page is found by comparing two such lists
//! (`graph_html::patch::diff`): the constants are equal without being looked into.

#![allow(unused_imports)]

use graph_std::VecList;
use std::borrow::Cow;

// ---------------------------------------------------------------- HTML as nodes

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Attr {
    pub name: Cow<'static, str>,
    pub value: Cow<'static, str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Open {
    pub attrs: VecList<Attr>,
    /// What the element is known by among its neighbours (its `key`, else its `id`), or "".
    pub key: Cow<'static, str>,
    pub kind: Cow<'static, str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Text {
    pub words: Cow<'static, str>,
}

/// Finished HTML, written as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Raw {
    pub html: Cow<'static, str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Close {
    pub kind: Cow<'static, str>,
}

/// `Node: Open | Text | Raw | Close`, told apart by `node`, which is not stored.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    Open(Open),
    Text(Text),
    Raw(Raw),
    Close(Close),
}

pub use profile_card::{ProfileCard, ProfileCardInputs, ProfileCardOutputs, ProfileCardSettled};

mod profile_card {
    use super::{Attr, Close, Node, Open, Text, VecList};
    use core::convert::Infallible;
    use graph_runtime::Mismatch;
    use graph_std::text::CharMap;
    use std::borrow::Cow;

    const fn attr(name: &'static str, value: &'static str) -> Attr {
        Attr { name: Cow::Borrowed(name), value: Cow::Borrowed(value) }
    }
    const fn open(kind: &'static str, key: &'static str, attrs: &'static [Attr]) -> Node {
        Node::Open(Open { attrs: VecList::from_static(attrs), key: Cow::Borrowed(key), kind: Cow::Borrowed(kind) })
    }
    const fn text(words: &'static str) -> Node {
        Node::Text(Text { words: Cow::Borrowed(words) })
    }
    const fn close(kind: &'static str) -> Node {
        Node::Close(Close { kind: Cow::Borrowed(kind) })
    }

    // The known attributes and nodes, built when compiling: the list copies them, it never
    // builds them.
    const CARD_ATTRS: &[Attr] = &[attr("class", "card bg-base-100 shadow-sm"), attr("id", "profile")];
    const CLASS_CARD_BODY: &[Attr] = &[attr("class", "card-body")];
    const CLASS_CARD_TITLE: &[Attr] = &[attr("class", "card-title")];
    const CLASS_FONT_BOLD: &[Attr] = &[attr("class", "font-bold")];
    const CLASS_BADGE_PRIMARY: &[Attr] = &[attr("class", "badge badge-primary")];
    const CLASS_BADGE_SUCCESS: &[Attr] = &[attr("class", "badge badge-success")];
    const CLASS_BADGE_GHOST: &[Attr] = &[attr("class", "badge badge-ghost")];
    const CLASS_CARD_ACTIONS: &[Attr] = &[attr("class", "card-actions justify-end")];
    const MESSAGE_ATTRS: &[Attr] =
        &[attr("class", "btn btn-primary btn-sm"), attr("hx-post", "/message"), attr("hx-swap", "none")];
    const CARD: Node = open("div", "profile", CARD_ATTRS);
    const CARD_BODY: Node = open("div", "", CLASS_CARD_BODY);
    const CARD_TITLE: Node = open("h2", "", CLASS_CARD_TITLE);
    const NAME: Node = open("p", "", CLASS_FONT_BOLD);
    const UNREAD: Node = open("p", "", &[]);
    const BADGE_PRIMARY: Node = open("span", "", CLASS_BADGE_PRIMARY);
    const BADGE_ONLINE: Node = open("span", "", CLASS_BADGE_SUCCESS);
    const BADGE_AWAY: Node = open("span", "", CLASS_BADGE_GHOST);
    const CARD_ACTIONS: Node = open("div", "", CLASS_CARD_ACTIONS);
    const MESSAGE: Node = open("button", "", MESSAGE_ATTRS);
    const P_CLOSE: Node = close("p");
    const SPAN_CLOSE: Node = close("span");
    const DIV_CLOSE: Node = close("div");

    /// `esc`: the four `replace`s as one table; `CharMap` writes the text straight into the
    /// formatter in one pass.
    const HTML_REPLACEMENTS: &[(char, &str)] = &[('&', "&amp;"), ('<', "&lt;"), ('>', "&gt;"), ('"', "&quot;")];

    const fn presence(online: bool) -> (&'static str, &'static str) {
        if online {
            ("badge badge-success", "online")
        } else {
            ("badge badge-ghost", "away")
        }
    }

    fn html(name: &str, unread: i32, online: bool) -> String {
        let (class, body) = presence(online);
        format!(
            "<div class=\"card bg-base-100 shadow-sm\" id=\"profile\"><div class=\"card-body\">\
             <h2 class=\"card-title\">Profile</h2><p class=\"font-bold\">{}</p>\
             <p>Unread: <span class=\"badge badge-primary\">{unread}</span></p>\
             <span class=\"{class}\">{body}</span><div class=\"card-actions justify-end\">\
             <button class=\"btn btn-primary btn-sm\" hx-post=\"/message\" hx-swap=\"none\">Message</button></div></div></div>",
            CharMap(name, HTML_REPLACEMENTS),
        )
    }

    fn nodes(name: &str, unread: i32, online: bool) -> VecList<Node> {
        let (badge, words) = if online { (BADGE_ONLINE, text("online")) } else { (BADGE_AWAY, text("away")) };
        VecList::from_vec(vec![
            CARD,
            CARD_BODY,
            CARD_TITLE,
            text("Profile"),
            close("h2"),
            NAME,
            Node::Text(Text { words: Cow::Owned(name.to_owned()) }),
            P_CLOSE,
            UNREAD,
            text("Unread: "),
            BADGE_PRIMARY,
            Node::Text(Text { words: Cow::Owned(unread.to_string()) }),
            SPAN_CLOSE,
            P_CLOSE,
            badge,
            words,
            SPAN_CLOSE,
            CARD_ACTIONS,
            MESSAGE,
            text("Message"),
            close("button"),
            DIV_CLOSE,
            DIV_CLOSE,
            DIV_CLOSE,
        ])
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
    pub struct ProfileCardInputs {
        pub name: String,
        pub unread: i32,
        pub online: bool,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct ProfileCardOutputs {
        pub html: String,
        pub nodes: VecList<Node>,
    }

    #[derive(Clone, Debug)]
    pub struct ProfileCard {
        name: String,
        unread: i32,
        online: bool,
        html: String,
        nodes: VecList<Node>,
        stale: bool,
        changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct ProfileCardSettled<'a> {
        g: &'a ProfileCard,
    }

    impl ProfileCard {
        /// `unread` is not in its set: `unread >= 0` does not hold.
        pub const UNREAD_NOT_UINT32: Mismatch = Mismatch::at(8, 4);

        /// # Errors
        ///
        /// [`Self::UNREAD_NOT_UINT32`] when `unread >= 0` does not hold.
        pub fn new(inputs: ProfileCardInputs) -> Result<Self, Mismatch> {
            if inputs.unread < 0 {
                return Err(Self::UNREAD_NOT_UINT32);
            }
            let ProfileCardInputs { name, unread, online } = inputs;
            let html = html(&name, unread, online);
            let nodes = nodes(&name, unread, online);
            Ok(Self { name, unread, online, html, nodes, stale: false, changed: false })
        }

        /// Sets `name`; the next `settle` reports what it reaches.
        pub fn set_name(&mut self, v: impl Into<String>) {
            let v = v.into();
            if self.name != v {
                self.name = v;
                self.stale = true;
            }
        }

        /// Sets `unread`, if it is in its set.
        ///
        /// # Errors
        ///
        /// [`Self::UNREAD_NOT_UINT32`] when `unread >= 0` does not hold; the struct keeps the old `unread`.
        pub fn set_unread(&mut self, v: i32) -> Result<(), Mismatch> {
            if v < 0 {
                return Err(Self::UNREAD_NOT_UINT32);
            }
            if self.unread != v {
                self.unread = v;
                self.stale = true;
            }
            Ok(())
        }

        /// Sets `online`; the next `settle` reports what it reaches.
        pub fn set_online(&mut self, v: bool) {
            if self.online != v {
                self.online = v;
                self.stale = true;
            }
        }

        /// Would `settle` do any work?
        pub const fn is_stale(&self) -> bool {
            self.stale
        }

        /// Brings every output up to date with the inputs given since the last settle.
        pub fn settle(&mut self) -> ProfileCardSettled<'_> {
            self.changed = false;
            if self.stale {
                // a setter marks the card only when its input differs, every input is shown,
                // and escaping keeps texts apart: both outputs change exactly when it is stale
                self.html = html(&self.name, self.unread, self.online);
                self.nodes = nodes(&self.name, self.unread, self.online);
                self.changed = true;
                self.stale = false;
            }
            ProfileCardSettled { g: self }
        }

        /// The outputs of the last settle.
        pub const fn settled(&self) -> ProfileCardSettled<'_> {
            ProfileCardSettled { g: self }
        }
    }

    impl<'a> ProfileCardSettled<'a> {
        pub const fn html(self) -> &'a str {
            self.g.html.as_str()
        }
        /// Whether `html` changed in the last settle.
        pub const fn html_changed(self) -> bool {
            self.g.changed
        }
        pub const fn nodes(self) -> &'a VecList<Node> {
            &self.g.nodes
        }
        /// Whether `nodes` changed in the last settle.
        pub const fn nodes_changed(self) -> bool {
            self.g.changed
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(self) -> ProfileCardOutputs {
            ProfileCardOutputs { html: self.g.html.clone(), nodes: self.g.nodes.clone() }
        }
    }

    graph_runtime::impl_graph!(ProfileCard, ProfileCardInputs, ProfileCardOutputs, ProfileCardSettled, Mismatch, result, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/components.rs`

graph_html::nodes!(Node, Attr);

#[cfg(test)]
mod tests {
    use super::*;
    use graph_html::patch::{diff, Op, Rendered};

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
        // the nodes written out are the same page
        assert_eq!(Rendered(s.nodes().as_slice()).to_string(), s.html());
    }

    #[test]
    fn a_settle_gives_the_ops_that_change_the_card_in_place() {
        let mut c = card();
        let before = c.settle().nodes().clone();
        // nothing given: nothing changed, and nothing to compare
        assert!(!c.settle().nodes_changed());
        c.set_unread(4).unwrap();
        let s = c.settle();
        assert!(s.nodes_changed());
        assert_eq!(diff(before.as_slice(), s.nodes().as_slice()), [Op::Text { path: vec![0, 2, 1, 0], text: "4".into() }]);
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
}
