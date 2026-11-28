//! Target: a form with three independent fields (the events design of 2026-11-28).
//! Hand-written first; the generator is to be changed to match.
//!
//! - **`match receive { t: Typed => t.text, None => "" }` keeps the value it gives**: one
//!   `String` per field, the newest `Typed`'s text moved in, starting at the `None` arm's `""`.
//! - **Three statements are three things**, each its own `In` variant (`In::Name`,
//!   `In::Email`, `In::Age`) and its own `String`; not a collection.

/// The program this is the target of.
pub const PROGRAM: &str = r#"Typed: { id, text: Str };
Field: EventHandler: { receive: None | Typed, text: match receive { t: Typed => t.text, None => "" } };
name:  Field: { id };
email: Field: { id };
age:   Field: { id };
"#;

/// `Typed`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Typed {
    pub text: String,
}

/// An event handed in, by the path of what hears it (a thing, or a list no thing owns).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum In {
    /// Into `name`.
    Name(Typed),
    /// Into `email`.
    Email(Typed),
    /// Into `age`.
    Age(Typed),
}

/// What the program sends to its outside things: one method per kind (none here).
pub trait Outputs {}

/// Every event sent outside, as one value: none here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Out {}

impl<F: FnMut(Out)> Outputs for F {}

impl Outputs for () {}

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
    /// The program before any event.
    #[must_use]
    pub const fn new() -> Self {
        Self { name_text: String::new(), email_text: String::new(), age_text: String::new() }
    }

    /// Hands in one event and handles what it causes; what goes outside goes to `out`.
    pub fn handle(&mut self, e: In, _out: &mut impl Outputs) {
        match e {
            In::Name(t) => self.name_text = t.text,
            In::Email(t) => self.email_text = t.text,
            In::Age(t) => self.age_text = t.text,
        }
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
        let mut app = App::new();
        assert_eq!((app.name_text.as_str(), app.email_text.as_str(), app.age_text.as_str()), ("", "", ""));
        for e in [In::Name(typed("A")), In::Email(typed("a@b")), In::Name(typed("Ann")), In::Age(typed("7"))] {
            app.handle(e, &mut ());
        }
        assert_eq!((app.name_text.as_str(), app.email_text.as_str(), app.age_text.as_str()), ("Ann", "a@b", "7"));
        app.handle(In::Age(typed("")), &mut ());
        assert_eq!(app.age_text, "");
    }
}
