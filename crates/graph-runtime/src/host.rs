//! What every library with a Rust side shares (book, "Events In, Events Out": the Rust side).
//!
//! A library whose things live outside the program (the browser's elements, a device's knobs)
//! declares its host as data in the language:
//!
//! ```text
//! browser: Host: { rust: "graph_html::BrowserApp", things: Element, events: BrowserEvent, commands: ElementCommand };
//! ```
//!
//! and the generator implements that trait for every program that includes the library. The
//! trait's shape is the same for every host, so nothing about one library is known to the
//! generator:
//!
//! ```ignore
//! pub trait BrowserApp<O: ?Sized = ()> {
//!     /// Where the host listens, and what crosses: only what the program reads.
//!     const LISTEN: &'static [Listen];
//!     /// What the program sends before any event (the first look at what it watches); the
//!     /// host calls it once. (A default that sends nothing.)
//!     fn start(&mut self, commands: &mut impl FnMut(&[Step], ElementCommand), out: &mut O) {}
//!     /// An event the host's thing at `at` reported; the commands the program sends the
//!     /// host's things go to `commands`, each with the path of the thing it is sent to (empty:
//!     /// the host itself); what it sends its own outside things goes to `out` (the program's
//!     /// generated `Outputs`).
//!     fn browser(&mut self, at: &[Step], event: BrowserEvent, commands: &mut impl FnMut(&[Step], ElementCommand), out: &mut O);
//! }
//! ```
//!
//! The path `at` is the thing's path through ids (`todos → rows → 4 → box`): its identity, the
//! same path the program's `to:` names. This module has the two pieces every host trait uses,
//! [`Step`] and [`Listen`], and reading a path a host was told back against `LISTEN`. Nothing
//! here allocates but [`read_path`]'s answer.

/// One step of a path through ids: a name the program gives a thing, or the key of a thing
/// made in a keyed collection (an event's place).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Step {
    /// A thing named in the program (`title_box`, `todos`, `rows`).
    Name(&'static str),
    /// The key of a thing made in a keyed collection.
    Key(u64),
}

/// Where a host listens, and what crosses: one kind of event on one thing (or on each thing
/// of a keyed collection). The generator writes a `const LISTEN: &[Listen]` of exactly what
/// the program reads: the kinds an element's narrowed `receive` names (or, left un-narrowed,
/// the kinds the program reads), the tests a kind is narrowed by (`KeyDown: { key: "Enter" |
/// "Escape" }`: other keys never leave the host), and the fields read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Listen {
    /// The thing's path; `None` where a key goes (`[todos, rows, None, box]`).
    pub at: &'static [Option<Step>],
    /// The kind of event, as the library names it (`Change`, `KeyDown`).
    pub kind: &'static str,
    /// Tests an event must pass to cross: a field and the values it may have. Empty: every
    /// event of the kind.
    pub only: &'static [(&'static str, &'static [&'static str])],
    /// The fields the program reads, as paths (`target.value`): only these cross.
    pub fields: &'static [&'static str],
}

impl Listen {
    /// Whether `at` is this listen's thing (a key where it has `None`).
    #[must_use]
    pub fn fits(&self, at: &[Step]) -> bool {
        self.at.len() == at.len()
            && self.at.iter().zip(at).all(|(l, s)| match (l, s) {
                (None, Step::Key(_)) => true,
                (Some(l), s) => l == s,
                (None, Step::Name(_)) => false,
            })
    }

    /// Whether an event passes this listen's tests, `value_of` giving each field's value.
    #[must_use]
    pub fn passes<'v>(&self, mut value_of: impl FnMut(&str) -> Option<&'v str>) -> bool {
        self.only.iter().all(|(f, values)| value_of(f).is_some_and(|v| values.contains(&v)))
    }
}

/// A path a host was told (by a browser, a device: its parts as text), read against the
/// program's `LISTEN` for an event of `kind`: each name as `LISTEN` spells it (so the
/// generated routing can match it against its constants), each key a number. `None` when no
/// listen has that path and kind: nothing is handed in (a thing no longer there, or one the
/// program does not listen to).
#[must_use]
pub fn read_path<S: AsRef<str>>(listen: &[Listen], kind: &str, parts: &[S]) -> Option<Vec<Step>> {
    'listens: for l in listen.iter().filter(|l| l.kind == kind && l.at.len() == parts.len()) {
        let mut at = Vec::with_capacity(parts.len());
        for (step, part) in l.at.iter().zip(parts) {
            let part = part.as_ref();
            match step {
                Some(Step::Name(n)) if *n == part => at.push(Step::Name(n)),
                Some(Step::Key(k)) if part.parse() == Ok(*k) => at.push(Step::Key(*k)),
                None => match part.parse() {
                    Ok(k) => at.push(Step::Key(k)),
                    Err(_) => continue 'listens,
                },
                _ => continue 'listens,
            }
        }
        return Some(at);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODOS: Step = Step::Name("todos");
    const ROWS: Step = Step::Name("rows");
    const BOX: Step = Step::Name("box");
    const LISTEN: &[Listen] = &[
        Listen { at: &[Some(Step::Name("title_box"))], kind: "KeyDown", only: &[("key", &["Enter", "Escape"])], fields: &["key"] },
        Listen { at: &[Some(TODOS), Some(ROWS), None, Some(BOX)], kind: "Change", only: &[], fields: &["target.checked"] },
    ];

    /// A path is read as `LISTEN` spells it, a key where it has none; a path or kind it does
    /// not list is nothing.
    #[test]
    fn a_path_is_read_against_listen() {
        assert_eq!(read_path(LISTEN, "KeyDown", &["title_box"]), Some(vec![Step::Name("title_box")]));
        assert_eq!(read_path(LISTEN, "Change", &["todos", "rows", "4", "box"]), Some(vec![TODOS, ROWS, Step::Key(4), BOX]));
        assert_eq!(read_path(LISTEN, "Change", &["todos", "rows", "x", "box"]), None);
        assert_eq!(read_path(LISTEN, "Click", &["title_box"]), None);
        assert_eq!(read_path::<&str>(LISTEN, "KeyDown", &[]), None);
        assert!(LISTEN[1].fits(&[TODOS, ROWS, Step::Key(9), BOX]));
        assert!(!LISTEN[1].fits(&[TODOS, ROWS, BOX, BOX]));
        assert!(LISTEN[0].passes(|_| Some("Enter")));
        assert!(!LISTEN[0].passes(|_| Some("a")));
        assert!(LISTEN[1].passes(|_| None));
    }

    /// The routing a generator writes matches paths against constants.
    #[test]
    fn a_path_matches_constants() {
        let at = read_path(LISTEN, "Change", &["todos", "rows", "4", "box"]).unwrap();
        let k = match at.as_slice() {
            [TODOS, ROWS, Step::Key(k), BOX] => Some(*k),
            _ => None,
        };
        assert_eq!(k, Some(4));
    }
}
