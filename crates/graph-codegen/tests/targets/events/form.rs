//! Target: a form with three independent fields (DESIGN_EVENTS.md, rewritten 2026-11-27,
//! case 6). Hand-written first; the generator is to be changed to match.
//!
//! - **`[t, ..] => t.text, [] => ""` keeps the newest event, as it is read**: one `String`
//!   per field, the newest `Typed`'s text moved in, starting at the `[]` arm's `""`.
//! - **Three statements are three things**, each with its own input (`In::Name`, `In::Email`,
//!   `In::Age`) and its own `String`; not a collection.
//! - (The design's field has a `view`, a page part read by no page here, which costs nothing;
//!   it needs `html.graph`, so it is left out of the program.)

/// The program this is the target of.
pub const PROGRAM: &str = r#"Typed: { id, text: Str };
Field: { steps: [Typed; _], text: match steps { [t, ..] => t.text, [] => "" }};
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
"#;

/// `Typed`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Typed {
    pub text: String,
}

/// An event handed in: one variant per input of the program.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `name`'s input.
    Name(Typed),
    /// Into `email`'s input.
    Email(Typed),
    /// Into `age`'s input.
    Age(Typed),
}

/// An event the program sends to the outside world: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

/// The program running: each field's text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct App {
    /// `name.text`.
    name_text: String,
    /// `email.text`.
    email_text: String,
    /// `age.text`.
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
        match event {
            In::Name(t) => self.name_text = t.text,
            In::Email(t) => self.email_text = t.text,
            In::Age(t) => self.age_text = t.text,
        }
        Vec::new()
    }
}

#[cfg(test)]
mod scenarios {
    use super::*;

    fn typed(text: &str) -> Typed {
        Typed { text: text.into() }
    }

    /// Each field shows the newest text typed into it, and only into it.
    #[test]
    fn each_field_has_its_own_text() {
        let (mut app, start) = App::new();
        assert!(start.is_empty());
        assert_eq!((app.name_text.as_str(), app.email_text.as_str(), app.age_text.as_str()), ("", "", ""));
        for e in [In::Name(typed("A")), In::Email(typed("a@b")), In::Name(typed("Ann")), In::Age(typed("7"))] {
            assert!(app.handle(e).is_empty());
        }
        assert_eq!((app.name_text.as_str(), app.email_text.as_str(), app.age_text.as_str()), ("Ann", "a@b", "7"));
        app.handle(In::Age(typed("")));
        assert_eq!(app.age_text, "");
    }
}
