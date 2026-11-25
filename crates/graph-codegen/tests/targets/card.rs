//! Target for the card of components (`crates/graph/examples/components/card.graph`, book
//! section 15, "Components and styles").
//!
//! The program writes a daisyUI card as structs: a `card` with a `badge` and a `btn` in it.
//! The card is `Html`, given to Rust as its `html`. Every element, attribute and class of it
//! is known, so none of that is left: `view` is one `format!` text with the three values that
//! arrive written into it (the name escaped as it is written, in one pass). What changed on a
//! page is found by reading two such texts back as trees and comparing them
//! (`graph_html::patch::parse` and `diff`).
//!
//! `unread: Int32: >= 0` is a set narrower than `i32`, so it is a type of its own, `Unread`,
//! that only its `new` makes (the test that was the card's door). With it the card has no
//! condition left: `new` returns the card and no setter can fail. `update` gives several
//! inputs at once.

#![allow(unused_imports)]

use graph_runtime::Refusal;

/// `unread`'s set, `Int32: >= 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Unread(i32);
impl Unread {
    /// A value is refused when it is not in `Int32: >= 0`.
    pub const REFUSAL: Refusal = Refusal::new("Int32: >= 0", "", "`>= 0` does not hold", 8, 4);
    /// # Errors
    ///
    /// [`Self::REFUSAL`] when `v < 0`.
    pub const fn new(v: i32) -> Result<Self, Refusal> {
        if v < 0 {
            return Err(Self::REFUSAL);
        }
        Ok(Self(v))
    }
    /// The value.
    pub const fn get(self) -> i32 {
        self.0
    }
}

pub use profile_card::{ProfileCard, ProfileCardInputs, ProfileCardOutputs, ProfileCardSettled};

mod profile_card {
    use super::Unread;
    use core::convert::Infallible;
    use graph_std::text::CharMap;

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

    fn view(name: &str, unread: Unread, online: bool) -> String {
        let (class, body) = presence(online);
        let unread = unread.get();
        format!(
            "<div class=\"card bg-base-100 shadow-sm\" id=\"profile\"><div class=\"card-body\">\
             <h2 class=\"card-title\">Profile</h2><p class=\"font-bold\">{}</p>\
             <p>Unread: <span class=\"badge badge-primary\">{unread}</span></p>\
             <span class=\"{class}\">{body}</span><div class=\"card-actions justify-end\">\
             <button class=\"btn btn-primary btn-sm\" hx-post=\"/message\" hx-swap=\"none\">Message</button></div></div></div>",
            CharMap(name, HTML_REPLACEMENTS),
        )
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
    pub struct ProfileCardInputs {
        pub name: String,
        pub unread: Unread,
        pub online: bool,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct ProfileCardOutputs {
        pub view: String,
    }

    #[derive(Clone, Debug)]
    pub struct ProfileCard {
        name: String,
        unread: Unread,
        online: bool,
        view: String,
        stale: bool,
        changed: bool,
    }

    #[derive(Clone, Copy)]
    pub struct ProfileCardSettled<'a> {
        g: &'a ProfileCard,
    }

    impl ProfileCard {
        /// Nothing to test: each input is of its set's type.
        #[must_use]
        pub fn new(inputs: ProfileCardInputs) -> Self {
            let ProfileCardInputs { name, unread, online } = inputs;
            let view = view(&name, unread, online);
            Self { name, unread, online, view, stale: false, changed: false }
        }

        /// The inputs the next `settle` works from.
        pub fn to_inputs(&self) -> ProfileCardInputs {
            ProfileCardInputs { name: self.name.clone(), unread: self.unread, online: self.online }
        }

        /// Changes several inputs at once, each as its setter would.
        pub fn update(&mut self, f: impl FnOnce(&mut ProfileCardInputs)) {
            let mut next = self.to_inputs();
            f(&mut next);
            self.set_name(next.name);
            self.set_unread(next.unread);
            self.set_online(next.online);
        }

        /// Sets `name`; the next `settle` reports what it reaches.
        pub fn set_name(&mut self, v: impl Into<String>) {
            let v = v.into();
            if self.name != v {
                self.name = v;
                self.stale = true;
            }
        }

        /// Sets `unread`; the next `settle` reports what it reaches.
        pub const fn set_unread(&mut self, v: Unread) {
            if self.unread.get() != v.get() {
                self.unread = v;
                self.stale = true;
            }
        }

        /// Sets `online`; the next `settle` reports what it reaches.
        pub const fn set_online(&mut self, v: bool) {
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
                // and escaping keeps texts apart: `view` changes exactly when it is stale
                self.view = view(&self.name, self.unread, self.online);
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
        pub const fn view(self) -> &'a str {
            self.g.view.as_str()
        }
        /// Whether `view` changed in the last settle.
        pub const fn view_changed(self) -> bool {
            self.g.changed
        }
        /// The outputs by value.
        #[must_use]
        pub fn to_outputs(self) -> ProfileCardOutputs {
            ProfileCardOutputs { view: self.g.view.clone() }
        }
    }

    graph_runtime::impl_graph!(ProfileCard, ProfileCardInputs, ProfileCardOutputs, ProfileCardSettled, Infallible, ok, Infallible, ok, view);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/components.rs`

#[cfg(test)]
mod tests {
    use super::*;
    use graph_html::patch::{diff, parse, Op, Rendered};

    fn card() -> ProfileCard {
        ProfileCard::new(ProfileCardInputs { name: "Ann <ann@example.com>".into(), unread: Unread::new(3).unwrap(), online: true })
    }

    #[test]
    fn the_card_is_written_with_its_classes_and_its_name_escaped() {
        let mut c = card();
        let s = c.settle();
        assert_eq!(
            s.view(),
            "<div class=\"card bg-base-100 shadow-sm\" id=\"profile\"><div class=\"card-body\">\
             <h2 class=\"card-title\">Profile</h2><p class=\"font-bold\">Ann &lt;ann@example.com&gt;</p>\
             <p>Unread: <span class=\"badge badge-primary\">3</span></p>\
             <span class=\"badge badge-success\">online</span><div class=\"card-actions justify-end\">\
             <button class=\"btn btn-primary btn-sm\" hx-post=\"/message\" hx-swap=\"none\">Message</button></div></div></div>"
        );
        // read back as its tree and written out: the same page
        assert_eq!(Rendered(&parse(s.view())).to_string(), s.view());
    }

    #[test]
    fn a_settle_gives_the_ops_that_change_the_card_in_place() {
        let mut c = card();
        let before = parse(c.settle().view());
        // nothing given: nothing changed, and nothing to compare
        assert!(!c.settle().view_changed());
        c.set_unread(Unread::new(4).unwrap());
        let s = c.settle();
        assert!(s.view_changed());
        let now = parse(s.view());
        assert_eq!(diff(&before, &now), [Op::Text { path: vec![0, 2, 1, 0], text: "4".into() }]);
        c.set_online(false);
        let s = c.settle();
        assert_eq!(
            diff(&now, &parse(s.view())),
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
        assert_eq!(e.inputs, "");
        assert_eq!(Unread::new(0).map(Unread::get), Ok(0));
    }

    #[test]
    fn an_update_gives_several_inputs_at_once() {
        let mut c = card();
        c.settle();
        c.update(|i| {
            i.name = "Bo".into();
            i.unread = Unread::new(9).unwrap();
        });
        assert_eq!(c.to_inputs(), ProfileCardInputs { name: "Bo".into(), unread: Unread::new(9).unwrap(), online: true });
        let s = c.settle();
        assert!(s.view_changed());
        assert!(s.view().contains("<p class=\"font-bold\">Bo</p>") && s.view().contains(">9</span>"));
        // given back as they are: nothing to do
        c.update(|i| i.online = true);
        assert!(!c.is_stale());
    }
}
