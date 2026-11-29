//! Target for the card of components (`crates/graph/examples/components/card.graph`, book
//! section 15, "Components and styles").
//!
//! The program writes a daisyUI card as structs: a `card` with a `badge` and a `btn` in it.
//! The card is `Html`, given to Rust as its `html`. Every element, attribute and class of it
//! is known, so none of that is left: `view` is one `format!` text with the three values that
//! arrive written into it (the name escaped as it is written, in one pass), worked out when it
//! is read and kept until an input changes. What changed on a page is found by reading two
//! such texts back as trees and comparing them (`graph_html::patch::parse` and `diff`).
//!
//! `unread: Int32: >= 0` is a set narrower than `i32`, so it is a type of its own, `Unread`,
//! that only its `new` makes (the test that was the card's door). With it the card has no
//! condition left: `new` returns the card and no update can fail.
//!
//! The cell is a `OnceCell`, so a `ProfileCard` is `Send` but not `Sync`; a `Sync` one would
//! have a `std::sync::OnceLock`, with the same code.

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

pub use profile_card::{ProfileCard, ProfileCardInputs, ProfileCardOutputs};

mod profile_card {
    use super::Unread;
    use core::cell::OnceCell;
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
        inputs: ProfileCardInputs,
        view: OnceCell<String>,
    }

    impl ProfileCard {
        /// Nothing to test: each input is of its set's type. Works nothing out.
        #[must_use]
        pub const fn new(inputs: ProfileCardInputs) -> Self {
            Self { inputs, view: OnceCell::new() }
        }

        /// The inputs the outputs are worked out from.
        pub const fn inputs(&self) -> &ProfileCardInputs {
            &self.inputs
        }

        /// Changes the inputs at once: `f` changes any of them. Every input is shown, so a
        /// change of any forgets `view`, to be written again when read.
        pub fn update(&mut self, f: impl FnOnce(&mut ProfileCardInputs)) {
            let old = self.inputs.clone();
            f(&mut self.inputs);
            if old != self.inputs {
                self.view.take();
            }
        }

        /// `update(|i| i.name = v)`.
        pub fn set_name(&mut self, v: impl Into<String>) {
            self.update(|i| i.name = v.into());
        }

        /// `update(|i| i.unread = v)`.
        pub fn set_unread(&mut self, v: Unread) {
            self.update(|i| i.unread = v);
        }

        /// `update(|i| i.online = v)`.
        pub fn set_online(&mut self, v: bool) {
            self.update(|i| i.online = v);
        }

        pub fn view(&self) -> &str {
            self.view.get_or_init(|| {
                #[cfg(test)]
                VIEW_RUNS.with(|n| n.set(n.get() + 1));
                let ProfileCardInputs { name, unread, online } = &self.inputs;
                view(name, *unread, *online)
            })
        }

        /// The outputs by value (each worked out if it is not yet).
        #[must_use]
        pub fn to_outputs(&self) -> ProfileCardOutputs {
            ProfileCardOutputs { view: self.view().to_owned() }
        }
    }

    // How many times `view` was written on this thread, for the tests.
    #[cfg(test)]
    thread_local! {
        pub(super) static VIEW_RUNS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }

    graph_runtime::impl_graph!(ProfileCard, ProfileCardInputs, ProfileCardOutputs, Infallible, ok, cells [view]);
}

// ---------------------------------------------------------------- the scenarios
// `crates/graph/tests/components.rs`

#[cfg(test)]
mod tests {
    use super::*;
    use graph_html::patch::{diff, parse, Command, Rendered, Step, Value};

    fn card() -> ProfileCard {
        ProfileCard::new(ProfileCardInputs { name: "Ann <ann@example.com>".into(), unread: Unread::new(3).unwrap(), online: true })
    }

    fn views() -> u32 {
        profile_card::VIEW_RUNS.with(std::cell::Cell::get)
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
        // read back as its tree and written out: the same page
        assert_eq!(Rendered(&parse(c.view())).to_string(), c.view());
    }

    #[test]
    fn an_update_gives_the_commands_that_change_the_card_in_place() {
        let mut c = card();
        let before = parse(c.view());
        // nothing given: the card is kept, not written again
        c.view();
        assert_eq!(views(), 1);
        c.set_unread(Unread::new(4).unwrap());
        let now = parse(c.view());
        assert_eq!(views(), 2);
        // the card is known by its `id`; inside it, each node by its place
        let at = |places: &[u32]| [Step::Key("profile".into())].into_iter().chain(places.iter().map(|&p| Step::Place(p))).collect::<Vec<_>>();
        assert_eq!(diff(&before, &now), [Command::TextChange { at: at(&[0, 2, 1, 0]), text: "4".into() }]);
        c.set_online(false);
        assert_eq!(
            diff(&now, &parse(c.view())),
            [
                Command::AttributeChange { at: at(&[0, 3]), name: "class".into(), value: Value::Text("badge badge-ghost".into()) },
                Command::TextChange { at: at(&[0, 3, 0]), text: "away".into() },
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
        c.view();
        c.update(|i| {
            i.name = "Bo".into();
            i.unread = Unread::new(9).unwrap();
        });
        assert_eq!(c.inputs(), &ProfileCardInputs { name: "Bo".into(), unread: Unread::new(9).unwrap(), online: true });
        assert!(c.view().contains("<p class=\"font-bold\">Bo</p>") && c.view().contains(">9</span>"));
        assert_eq!(views(), 2);
        // given back as they are: nothing is forgotten
        c.update(|i| i.online = true);
        c.view();
        assert_eq!(views(), 2);
    }
}
