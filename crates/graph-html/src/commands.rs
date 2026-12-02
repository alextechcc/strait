//! The commands a program works out, read as Rust [`Command`]s: what a host does with a
//! `Patch` (`html.graph`) before it sends it to a browser.
//!
//! In the language a command is a struct of one of `html.graph`'s kinds (`Insertion`, `Removal`,
//! `Move`, `TextChange`, `AttributeChange`, `FadeOut`, `ClassAddition`, `DelayedRemoval`), its `at` a
//! list of steps (`{ key: k }` or `{ place: n }`). What an `Insertion` puts in is a value: an
//! element, a text or any `Html`, read here as a tree of [`Node`]s and written for the
//! browser with its keys ([`ForBrowser`]), so that a later command's path finds them.
//!
//! ```ignore
//! let program = graph_compiler::Source::text(&source).evaluate()?;
//! let changes = program.eval_expr("(Diff: { from: [], to: page }).changes", &[])?;
//! let commands = graph_html::commands::read(&program, &changes)?;
//! let json = graph_html::patch::CommandsJson(&commands).to_string();
//! ```

use crate::patch::{Attr, Command, ForBrowser, Node, Step, Value, VOID};
use graph_compiler::book::data::{Handle, Look};
use graph_compiler::book::BookProgram;
use std::borrow::Cow;

type R<T> = Result<T, String>;

/// The commands of `value`: a list of commands, or a struct with `changes` (a `Patch`).
pub fn read(program: &BookProgram, value: &Handle) -> R<Vec<Command>> {
    let list = match look(program, value)? {
        Look::List(items) => items,
        Look::Struct(fields) if fields.iter().any(|f| f == "changes") => match look(program, &field(program, value, "changes")?)? {
            Look::List(items) => items,
            _ => return Err("a `Patch`'s `changes` is a list of commands".into()),
        },
        _ => return Err("commands are a list, or a `Patch` holding one".into()),
    };
    list.iter().map(|c| command(program, c)).collect()
}

/// One command.
pub fn command(program: &BookProgram, c: &Handle) -> R<Command> {
    let kind = kind(program, c)?;
    let at = path(program, &field(program, c, "at")?)?;
    let text = |name: &str| -> R<String> {
        match look(program, &field(program, c, name)?)? {
            Look::Text(t) | Look::Number(t) => Ok(t),
            _ => Err(format!("the `{name}` of `{kind}` is a text")),
        }
    };
    let number = |name: &str| -> R<u64> { text(name)?.parse().map_err(|_| format!("the `{name}` of `{kind}` is a whole number")) };
    Ok(match kind.as_str() {
        "Insertion" => Command::Insertion { at, html: ForBrowser(&nodes(program, &field(program, c, "html")?)?).to_string() },
        "Removal" => Command::Removal { at },
        "Move" => Command::Move { at, place: number("place")? as u32 },
        "TextChange" => Command::TextChange { at, text: text("text")? },
        "AttributeChange" => {
            let value = match look(program, &field(program, c, "value")?)? {
                Look::Bool(true) => Value::On,
                Look::Bool(false) => Value::Off,
                Look::Text(t) | Look::Number(t) => Value::Text(t),
                _ => return Err("the `value` of `AttributeChange` is a text or a `Bool`".into()),
            };
            Command::AttributeChange { at, name: text("name")?, value }
        }
        "FadeOut" => Command::FadeOut { at, ms: number("ms")? },
        "ClassAddition" => Command::ClassAddition { at, name: text("name")? },
        "DelayedRemoval" => Command::DelayedRemoval { at, ms: number("ms")? },
        other => return Err(format!("`{other}` is not a command of the page")),
    })
}

/// Which command a struct is: the kind its `id` names.
fn kind(program: &BookProgram, c: &Handle) -> R<String> {
    if let Some(id) = program.field_of(c, "id").map_err(|e| e.to_string())? {
        if let Look::Tag(kind) = look(program, &id)? {
            return Ok(kind);
        }
    }
    Err("a command is a struct of one of `html.graph`'s kinds".into())
}

/// A path: `{ key: k }` and `{ place: n }` steps.
fn path(program: &BookProgram, at: &Handle) -> R<Vec<Step>> {
    let Look::List(steps) = look(program, at)? else {
        return Err("a command's `at` is a list of steps".into());
    };
    steps
        .iter()
        .map(|s| {
            if let Some(k) = program.field_of(s, "key").map_err(|e| e.to_string())? {
                return match look(program, &k)? {
                    Look::Text(t) | Look::Number(t) => Ok(Step::Key(t)),
                    Look::Tag(t) => Ok(Step::Key(address(&t))),
                    _ => Err("a step's `key` is a text, a number or an id".into()),
                };
            }
            match look(program, &field(program, s, "place")?)? {
                Look::Number(n) => n.parse().map(Step::Place).map_err(|_| "a step's `place` is a whole number".into()),
                _ => Err("a step is `{ key: k }` or `{ place: n }`".into()),
            }
        })
        .collect()
}

/// What a `body` holds, as nodes: an element (with its key), a component as its `view` (known
/// by the component's `key` when it has one), a keyed list (`keyed_rows`) as its rows, a text,
/// a number, finished HTML, or a list of these (`html.graph`'s `nodes_of`).
pub fn nodes(program: &BookProgram, h: &Handle) -> R<Vec<Node>> {
    let mut out = Vec::new();
    walk(program, h, None, &mut out)?;
    Ok(out)
}

fn walk(program: &BookProgram, h: &Handle, key: Option<String>, out: &mut Vec<Node>) -> R<()> {
    match look(program, h)? {
        Look::Text(t) | Look::Number(t) => out.push(Node::Text(Cow::Owned(t))),
        Look::List(items) => {
            for x in &items {
                walk(program, x, None, out)?;
            }
        }
        Look::Struct(fields) if fields.iter().any(|f| f == "element") => out.push(element(program, h, &fields, key)?),
        Look::Struct(fields) if fields.iter().any(|f| f == "view") => {
            let key = match key {
                Some(k) => Some(k),
                None => known(program, h, "key")?,
            };
            walk(program, &field(program, h, "view")?, key, out)?
        }
        // a keyed list (`keyed_rows`, no component): its rows, each with its key
        Look::Struct(fields) if fields.iter().any(|f| f == "rows") && fields.iter().any(|f| f == "shown") => {
            walk(program, &field(program, h, "shown")?, None, out)?
        }
        // a thing held inside another thing (a page's view holds its elements that hear as
        // their ids): the thing itself, as its id names it
        Look::Struct(fields) if fields == ["id"] => {
            let Look::Tag(name) = look(program, &field(program, h, "id")?)? else {
                return Err("what is put in is a text, a number, an `Html` or a list of these, not an event".into());
            };
            // (as the runtime found it; a thing at a statement of its own is that statement)
            let thing = match program.thing_named(&name) {
                Some(t) => t,
                None => program.eval_expr(&name, &[]).map_err(|e| format!("the thing `{name}` held in a page: {e}"))?,
            };
            walk(program, &thing, key, out)?
        }
        Look::Struct(fields) if fields.iter().any(|f| f == "html") => match look(program, &field(program, h, "html")?)? {
            Look::Text(t) => out.push(Node::Raw(Cow::Owned(t))),
            _ => return Err("an `Html` whose `html` is a set of many texts".into()),
        },
        other => {
            let what = match other {
                Look::Struct(fs) => format!("a struct of {}", fs.join(", ")),
                Look::Other(t) => t,
                Look::NotKnown => "a set of many values".into(),
                Look::Tag(t) => format!("the id {t}"),
                _ => "a Bool".into(),
            };
            return Err(format!("what is put in is a text, a number, an `Html` or a list of these, not {what}"));
        }
    }
    Ok(())
}

/// The field `name` of `h` as a text, when it is a text, a number or an id (an id as its
/// address, [`address`]).
fn known(program: &BookProgram, h: &Handle, name: &str) -> R<Option<String>> {
    Ok(match program.field_of(h, name).map_err(|e| e.to_string())? {
        Some(v) => match look(program, &v)? {
            Look::Text(t) | Look::Number(t) => Some(t),
            Look::Tag(t) => Some(address(&t)),
            _ => None,
        },
        None => None,
    })
}

/// Whether `h` is an event: a struct with the id of its kind.
pub(crate) fn is_event(program: &BookProgram, h: &Handle) -> R<bool> {
    Ok(match program.field_of(h, "id").map_err(|e| e.to_string())? {
        Some(id) => matches!(look(program, &id)?, Look::Tag(_)),
        None => false,
    })
}

fn element(program: &BookProgram, h: &Handle, fields: &[String], given_key: Option<String>) -> R<Node> {
    let text_of = |name: &str| known(program, h, name);
    let kind = text_of("element")?.ok_or("an element's `element` is a text")?;
    let key = match given_key {
        Some(k) => k,
        None => match text_of("key")? {
            Some(k) => k,
            None => text_of("id")?.unwrap_or_default(),
        },
    };
    let mut attrs = Vec::new();
    for f in fields {
        // an element that hears events (an `EventHandler`) is written with its address, the
        // path of its id (`data-at="counter.plus"`), which the page script names it by and
        // which is also what it is known by (its key); its own fields are no attributes
        // (`html.graph`'s `NotAttr`)
        if f == "events" {
            if let Some(at) = text_of("id")? {
                attrs.push(Attr::new("data-at", at));
            }
            continue;
        }
        if NOT_ATTR.contains(&f.as_str()) || HANDLER_FIELDS.contains(&f.as_str()) {
            continue;
        }
        let value = field(program, h, f)?;
        match look(program, &value)? {
            // (ARIA's `true` and `false` are texts: `aria-hidden="true"`, `html.graph`'s `attr_value`)
            Look::Bool(b) if f.starts_with("aria_") => attrs.push(Attr::new(attr_name(f), b.to_string())),
            Look::Bool(true) => attrs.push(Attr::alone(attr_name(f))),
            Look::Text(t) | Look::Number(t) => attrs.push(Attr::new(attr_name(f), t)),
            // a handler: written alone, so the browser knows the element listens
            Look::Struct(_) if is_event(program, &value)? => attrs.push(Attr::alone(attr_name(f))),
            _ => {}
        }
    }
    let mut children = Vec::new();
    if !VOID.contains(&kind.as_str()) {
        if let Some(body) = program.field_of(h, "body").map_err(|e| e.to_string())? {
            walk(program, &body, None, &mut children)?;
        }
    }
    Ok(Node::El { kind: Cow::Owned(kind), key: Cow::Owned(key), attrs, children })
}

fn look(program: &BookProgram, h: &Handle) -> R<Look> {
    program.look(h).map_err(|e| e.to_string())
}

fn field(program: &BookProgram, h: &Handle, name: &str) -> R<Handle> {
    program.field_of(h, name).map_err(|e| e.to_string())?.ok_or_else(|| format!("no field `{name}`"))
}

/// The fields of an element that are not attributes: `html.graph`'s `NotAttr`.
pub(crate) const NOT_ATTR: &[&str] = &["element", "body", "key", "on_removed", "content_type", "template", "values", "html", "display"];

/// The fields of an `EventHandler` (and those it has only when written), which an element
/// that hears has and are no attributes: `html.graph`'s `NotAttr`.
pub(crate) const HANDLER_FIELDS: &[&str] = &["taken", "event", "events", "rates", "rate", "steps", "sent", "state", "states", "send", "quiet", "at_most", "in_groups_of"];

/// What a browser knows a thing by: the path of its id, its steps joined by `.` (the id
/// `todos → rows → 4 → done_box` is `todos.rows.4.done_box`), as an element that hears is
/// written (`data-at`) and as a command's path names an element known by its id.
pub fn address(id: &str) -> String {
    id.split(" → ").collect::<Vec<_>>().join(".")
}

/// `html.graph`'s `attr_name`: `_` is `-`.
pub(crate) fn attr_name(field: &str) -> String {
    field.replace('_', "-")
}
