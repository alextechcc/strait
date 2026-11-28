//! **Replaced** by `events/form.rs` (the events design as rewritten 2026-11-27; README, "Targets for
//! the new design"). Kept, on the earlier pieces, until the generator moves.
//!
//! Target: a form of three independent fields (DESIGN_EVENTS.md, case 6; `FORM` in
//! `crates/graph-compiler/tests/events.rs`). Hand-written first; the generator is to be
//! changed to match.
//!
//! `Field`'s `text` is `events_in[-1].text ?? ""`: it reads only the newest event, so each
//! field keeps one `String`, what that event carried, and starts at the `??`'s `""`. None is a
//! `Machine` and none keeps its events. A `Typed` to a field is a direct update of that
//! field's text; the three are three fields of `App`, one per statement, not a collection:
//! each is addressed by name.
//!
//! Every kind of this program has a `text` (there is only `Typed`), so `events_in[-1].text` is
//! never missing once a field has heard something; with a kind that has no `text`, the
//! newest event being one would give `""` again (`?? ""`), and that arm would set it.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Typed: { id, text: Str };
Field: Receiver: { text: events_in[-1].text ?? "" };
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
"#;

/// The things in the program an event can be handed to, and the channels.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum To {
    Name,
    Email,
    Age,
    /// A channel: nothing here listens to one.
    Topic(String),
}

/// An event handed in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    Typed { to: To, text: String },
}

/// An event the program sends outside: none here.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

/// The program running: each field's text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    name_text: String,
    email_text: String,
    age_text: String,
}

impl App {
    /// Hands in `Start`: nothing is sent.
    #[must_use]
    pub fn new() -> (Self, Vec<Out>) {
        (Self::default(), Vec::new())
    }

    /// Hands in one event, handles what it causes, and gives what was sent outside.
    pub fn handle(&mut self, event: In) -> Vec<Out> {
        let In::Typed { to, text } = event;
        match to {
            To::Name => self.name_text = text,
            To::Email => self.email_text = text,
            To::Age => self.age_text = text,
            To::Topic(_) => {}
        }
        Vec::new()
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;
    use graph_compiler::book::events::App as Evaluated;

    fn typed(to: To, text: &str) -> (In, String) {
        let name = match &to {
            To::Name => "name".to_string(),
            To::Email => "email".to_string(),
            To::Age => "age".to_string(),
            To::Topic(t) => format!("{t:?}"),
        };
        (In::Typed { to, text: text.into() }, format!("Typed: {{ to: {name}, text: {text:?} }}"))
    }

    /// The Rust and the evaluator agree, event by event: nothing is sent, and each field's
    /// text is the same.
    #[test]
    #[ignore = "waits for the new design's lowering: an earlier-design program (Receiver, Sender, Machine), which the evaluator's library no longer has"]
    fn the_app_and_the_evaluator_agree() {
        let (mut ev, first) = Evaluated::new(PROGRAM).unwrap_or_else(|e| panic!("{e}"));
        let (mut app, start) = App::new();
        assert!(first.is_empty() && start.is_empty());
        let script = [
            typed(To::Name, "Ann"),
            typed(To::Email, "ann@x"),
            typed(To::Name, "Anna"),
            typed(To::Topic("all".into()), "nobody"),
            typed(To::Age, "41"),
            typed(To::Age, ""),
        ];
        for (rust, text) in script {
            assert!(app.handle(rust).is_empty());
            assert!(ev.handle(&text).unwrap_or_else(|e| panic!("{text}: {e}")).is_empty());
            assert_eq!(format!("{:?}", app.name_text), ev.show("name.text").unwrap(), "{text}");
            assert_eq!(format!("{:?}", app.email_text), ev.show("email.text").unwrap(), "{text}");
            assert_eq!(format!("{:?}", app.age_text), ev.show("age.text").unwrap(), "{text}");
        }
        assert_eq!((app.name_text.as_str(), app.email_text.as_str(), app.age_text.as_str()), ("Anna", "ann@x", ""));
    }
}
