//! `Ui`: what a type looks like as an editor. One renderer draws any of it, by recursion.

use crate::Json;

/// The editor of a type. Its values travel as JSON, in the form given with each kind.
#[derive(Clone, Debug, PartialEq)]
pub enum Ui {
    /// One value, nothing to edit: `()`, a unit struct, a unit variant's body. JSON: `null`.
    Unit,
    /// JSON: `true`, `false`.
    Bool,
    /// A whole number of the type `ty`, within `min ..= max` (decimal texts: an `i128`'s
    /// bounds are not JSON numbers; `None`: no bound). JSON: a number, or the same digits as
    /// a text (what a browser must send beyond 2^53).
    Int { ty: String, min: Option<String>, max: Option<String> },
    /// `f32` or `f64` (`ty`). JSON: a number, or `"NaN"`, `"inf"`, `"-inf"`.
    Float { ty: String },
    /// An exact number that need not be whole. JSON: a text, `"3"`, `"-7/2"` or `"2.5"`.
    Ratio { ty: String },
    /// One character. JSON: a text of one character.
    Char,
    /// A text; `pattern` is a regular expression every value matches whole, when the type
    /// has one. JSON: a text. The page shows it in double quotes wherever it is.
    Str { pattern: Option<String> },
    /// JSON: `null`, or `{"some": value}` (so that `Some(None)` is not `None`).
    Option(Box<Ui>),
    /// Members in order, between `min` and `max` of them (`[T; 3]`: both 3). JSON: a list.
    List { item: Box<Ui>, min: Option<u64>, max: Option<u64> },
    /// Members, each once. JSON: a list.
    Set { item: Box<Ui> },
    /// One value of each. JSON: a list.
    Tuple(Vec<Ui>),
    /// JSON: a list of `[key, value]` (a key need not be a text).
    Map { key: Box<Ui>, value: Box<Ui> },
    /// JSON: an object of the fields. A tuple struct's fields are named `0`, `1`, ….
    Struct { name: String, fields: Vec<(String, Ui)> },
    /// One of the variants: pick it, then give its body (`Unit`: nothing more; one unnamed
    /// field: that field's editor; several: a `Tuple`; named ones: a `Struct`).
    /// JSON: `"Name"` for a body `Unit`, else `{"Name": body}`.
    Enum { name: String, variants: Vec<(String, Ui)> },
    /// One of a few values of `of`, each in `of`'s JSON form: a set such as `"fast" | "slow"`.
    OneOf { of: Box<Ui>, values: Vec<Json> },
    /// The struct or enum of this name that this one is inside of: a type that holds itself
    /// (`struct Tree { kids: Vec<Tree> }`). JSON: as that type's.
    Ref(String),
    /// A value written in the language, in the set `set`: for a set of the language that has
    /// no editor of its own. JSON: the text written.
    Expr { set: String },
    /// The editor `of`, for a set narrower than `of` can show (a condition, a pattern beside
    /// another, a list's least length): the value is also checked against `set`, written as
    /// the language writes it, while it is edited, and is not taken until it is in it.
    /// JSON: as `of`'s; the schema is `of`'s with `"checked": set`.
    Checked { of: Box<Ui>, set: String },
    /// The editor `of`, whose set depends on the values of other inputs (`from`, their
    /// paths): `author: in users` is one of the users given now, and `of` holds the choices
    /// as they are now. JSON: as `of`'s; the schema is `of`'s with `"from": [paths]`.
    From { of: Box<Ui>, from: Vec<String> },
    /// A value decided by another value (`user: author`; `by` is how the program writes
    /// it): shown, not edited. JSON: as `of`'s; the schema is `of`'s with `"decided_by": by`.
    Decided { of: Box<Ui>, by: String },
}

/// A schema with one more key: what a wrapper adds to the editor it wraps.
fn with(inner: Json, key: &str, v: Json) -> Json {
    match inner {
        Json::Obj(mut fields) => {
            fields.retain(|(k, _)| k != key);
            fields.push((key.to_string(), v));
            Json::Obj(fields)
        }
        other => other,
    }
}

impl Ui {
    pub fn int(ty: &str, min: impl ToString, max: impl ToString) -> Ui {
        Ui::Int { ty: ty.into(), min: Some(min.to_string()), max: Some(max.to_string()) }
    }
    pub fn list(item: Ui) -> Ui {
        Ui::List { item: Box::new(item), min: None, max: None }
    }

    /// The schema as JSON, as the page reads it: `{"kind": "int", "type": "u8", …}`.
    pub fn to_json(&self) -> Json {
        let opt = |x: &Option<String>| x.clone().map_or(Json::Null, Json::Str);
        let n = |x: &Option<u64>| x.map_or(Json::Null, Json::num);
        let pairs = |xs: &[(String, Ui)]| {
            Json::Arr(xs.iter().map(|(k, u)| Json::Arr(vec![Json::str(k.as_str()), u.to_json()])).collect())
        };
        let kind = |k: &str, rest: Vec<(&str, Json)>| {
            let mut fields = vec![("kind".to_string(), Json::str(k))];
            fields.extend(rest.into_iter().map(|(k, v)| (k.to_string(), v)));
            Json::Obj(fields)
        };
        match self {
            Ui::Unit => kind("unit", vec![]),
            Ui::Bool => kind("bool", vec![]),
            Ui::Int { ty, min, max } => {
                kind("int", vec![("type", Json::str(ty.as_str())), ("min", opt(min)), ("max", opt(max))])
            }
            Ui::Float { ty } => kind("float", vec![("type", Json::str(ty.as_str()))]),
            Ui::Ratio { ty } => kind("ratio", vec![("type", Json::str(ty.as_str()))]),
            Ui::Char => kind("char", vec![]),
            Ui::Str { pattern } => kind("str", vec![("pattern", opt(pattern))]),
            Ui::Option(x) => kind("option", vec![("some", x.to_json())]),
            Ui::List { item, min, max } => {
                kind("list", vec![("item", item.to_json()), ("min", n(min)), ("max", n(max))])
            }
            Ui::Set { item } => kind("set", vec![("item", item.to_json())]),
            Ui::Tuple(items) => kind("tuple", vec![("items", Json::Arr(items.iter().map(Ui::to_json).collect()))]),
            Ui::Map { key, value } => kind("map", vec![("key", key.to_json()), ("value", value.to_json())]),
            Ui::Struct { name, fields } => {
                kind("struct", vec![("name", Json::str(name.as_str())), ("fields", pairs(fields))])
            }
            Ui::Enum { name, variants } => {
                kind("enum", vec![("name", Json::str(name.as_str())), ("variants", pairs(variants))])
            }
            Ui::OneOf { of, values } => kind("oneof", vec![("of", of.to_json()), ("values", Json::Arr(values.clone()))]),
            Ui::Ref(name) => kind("ref", vec![("name", Json::str(name.as_str()))]),
            Ui::Expr { set } => kind("expr", vec![("set", Json::str(set.as_str()))]),
            Ui::Checked { of, set } => with(of.to_json(), "checked", Json::str(set.as_str())),
            Ui::From { of, from } => {
                with(of.to_json(), "from", Json::Arr(from.iter().map(|f| Json::str(f.as_str())).collect()))
            }
            Ui::Decided { of, by } => with(of.to_json(), "decided_by", Json::str(by.as_str())),
        }
    }
}
