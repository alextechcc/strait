//! The Inputs pane's editors as graph-ui schemas. The page has one renderer, over
//! `graph_ui::Ui`; an input of the program is described by the compiler (`InputShape`),
//! which is turned into a `Ui` here, and what the page sends back (a value in the `Ui`'s
//! JSON form) is written in the language here, to be given to the program.

use graph_compiler::book::view::InputShape as S;
use graph_ui::Ui;
use serde_json::Value;

use graph_codegen::runner::{choice_labels, one_value, text_of, vals, Vals};

/// The editor of an input, as a graph-ui schema (`graph_codegen::runner::editor`).
#[allow(dead_code)]
pub(crate) fn shape_ui(s: &S) -> Ui {
    graph_codegen::runner::editor(s)
}

/// The schema as the page reads it.
pub(crate) fn ui_json(s: &S) -> Value {
    json_of(&shape_ui(s))
}

/// A schema as the page reads it.
pub(crate) fn json_of(ui: &Ui) -> Value {
    serde_json::from_str(&ui.to_json().to_string()).unwrap_or(Value::Null)
}

fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "nothing",
        Value::Bool(_) => "a Bool",
        Value::Number(_) => "a number",
        Value::String(_) => "a text",
        Value::Array(_) => "a list",
        Value::Object(_) => "a struct",
    }
}

/// A number from the page (a JSON number, or its digits as a text) as it was sent.
fn number_text(v: &Value) -> Result<String, String> {
    match v {
        Value::Number(n) => Ok(n.to_string()),
        Value::String(s) if !s.trim().is_empty() => Ok(s.trim().to_string()),
        other => Err(format!("expected a number, got {}", kind(other))),
    }
}

/// The variant of an enum value (`"Name"` or `{"Name": body}`) and its body.
fn variant(v: &Value) -> Result<(&str, &Value), String> {
    match v {
        Value::String(s) => Ok((s, &Value::Null)),
        Value::Object(o) if o.len() == 1 => {
            let (k, body) = o.iter().next().unwrap();
            Ok((k, body))
        }
        other => Err(format!("expected one of the alternatives, got {}", kind(other))),
    }
}

fn members(v: &Value) -> Result<&Vec<Value>, String> {
    v.as_array().ok_or_else(|| format!("expected a list, got {}", kind(v)))
}

/// A value from the page, in the JSON form of `shape_ui(s)`, written in the language.
/// Whether it is in the input's set is the compiler's to say, when it is given.
pub(crate) fn shape_text(s: &S, v: &Value) -> Result<String, String> {
    match s {
        S::Text { .. } => match v.as_str().map(str::trim) {
            Some(t) if !t.is_empty() => Ok(t.to_string()),
            _ => Err("write a value".into()),
        },
        S::Bool => v.as_bool().map(|b| b.to_string()).ok_or_else(|| format!("expected true or false, got {}", kind(v))),
        // every character is part of the text, quotes too; its escapes are Rust's
        S::Str { .. } => v.as_str().map(|t| format!("{t:?}")).ok_or_else(|| format!("expected a text, got {}", kind(v))),
        S::Number { float, whole, .. } => {
            let t = number_text(v)?;
            let n = crate::values::plain_number(&t)
                .ok_or_else(|| format!("{t} is not a number the language writes (it has no NaN and no infinity)"))?;
            if *whole && n.contains('.') {
                return Err(format!("{n} is not a whole number"));
            }
            Ok(match float {
                Some(k) => crate::values::literal(k, &n),
                None => n,
            })
        }
        S::Values(values) => {
            let found = match (vals(values), v) {
                (Vals::Range(..) | Vals::Ints, _) => {
                    let t = number_text(v)?;
                    values.iter().find(|x| **x == t).cloned()
                }
                (Vals::Strs(texts), Value::String(t)) => texts.iter().position(|x| x == t).map(|k| values[k].clone()),
                (Vals::Labels, Value::String(t)) => values.iter().find(|x| *x == t).cloned(),
                _ => None,
            };
            found.ok_or_else(|| format!("{v} is not one of {}", values.join(", ")))
        }
        S::Either(alts) => {
            let (name, body) = variant(v)?;
            let (_, a) = alts.iter().find(|(l, _)| l == name).ok_or_else(|| format!("no alternative {name}"))?;
            match one_value(a) {
                Some(x) => Ok(x.clone()),
                None => shape_text(a, body),
            }
        }
        S::Optional(x) => match v {
            Value::Null => Ok("None".into()),
            Value::Object(o) if o.len() == 1 && o.contains_key("some") => shape_text(x, &o["some"]),
            other => Err(format!("expected None or a value, got {}", kind(other))),
        },
        S::List { member, .. } => {
            let mut parts = Vec::new();
            for (k, x) in members(v)?.iter().enumerate() {
                parts.push(shape_text(member, x).map_err(|e| format!("member {}: {e}", k + 1))?);
            }
            Ok(format!("[{}]", parts.join(", ")))
        }
        S::Tuple(items) => {
            let given = members(v)?;
            if given.len() != items.len() {
                return Err(format!("expected {} values, got {}", items.len(), given.len()));
            }
            let mut parts = Vec::new();
            for (k, (s, x)) in items.iter().zip(given).enumerate() {
                parts.push(shape_text(s, x).map_err(|e| format!("place {}: {e}", k + 1))?);
            }
            Ok(format!("[{}]", parts.join(", ")))
        }
        S::Struct { name, fields } => struct_text(name.as_deref(), fields, None, v),
        S::Choice { alts, tell } => {
            let (name, body) = variant(v)?;
            let k = choice_labels(alts).iter().position(|l| l == name).ok_or_else(|| format!("no alternative {name}"))?;
            // the field that tells the alternatives apart is written with the one picked, so
            // the value is only that one (book section 5)
            let told = tell.as_ref().and_then(|(f, values)| Some((f.as_str(), values.get(k)?.as_str())));
            match &alts[k] {
                S::Struct { name, fields } => struct_text(name.as_deref(), fields, told, body),
                other => shape_text(other, body),
            }
        }
        S::Map { key, value } => {
            let mut parts = Vec::new();
            for (k, x) in members(v)?.iter().enumerate() {
                let pair = x.as_array().filter(|p| p.len() == 2).ok_or_else(|| format!("pair {}: expected [key, value]", k + 1))?;
                let key = shape_text(key, &pair[0]).map_err(|e| format!("pair {}: its name: {e}", k + 1))?;
                if parts.iter().any(|(q, _): &(String, String)| *q == key) {
                    return Err(format!("pair {}: the name {key} is there twice", k + 1));
                }
                parts.push((key, shape_text(value, &pair[1]).map_err(|e| format!("pair {}: {e}", k + 1))?));
            }
            let pairs: Vec<String> = parts.iter().map(|(k, v)| format!("[{k}, {v}]")).collect();
            Ok(format!("{{ self[k for [k, v] in [{}]]: v }}", pairs.join(", ")))
        }
        S::SetData { member } => {
            let mut parts: Vec<String> = Vec::new();
            for (k, x) in members(v)?.iter().enumerate() {
                let m = shape_text(member, x).map_err(|e| format!("member {}: {e}", k + 1))?;
                if parts.contains(&m) {
                    return Err(format!("member {}: {m} is there twice: a set holds each once", k + 1));
                }
                parts.push(m);
            }
            Ok(format!("{{ self[m for m in [{}]]: None }}", parts.join(", ")))
        }
    }
}

fn struct_text(name: Option<&str>, fields: &[(String, S)], told: Option<(&str, &str)>, v: &Value) -> Result<String, String> {
    let o = v.as_object().ok_or_else(|| format!("expected a struct's fields, got {}", kind(v)))?;
    let mut parts: Vec<String> = told.iter().map(|(f, x)| format!("{f}: {x}")).collect();
    for (f, s) in fields {
        let x = o.get(f).ok_or_else(|| format!("{f}: not given"))?;
        parts.push(format!("{f}: {}", shape_text(s, x).map_err(|e| format!("{f}: {e}"))?));
    }
    let body = if parts.is_empty() { "{}".to_string() } else { format!("{{ {} }}", parts.join(", ")) };
    Ok(match name {
        Some(n) => format!("{n}: {body}"),
        None => body,
    })
}

/// A value written in the language as the editor shows it (the JSON form of `shape_ui(s)`),
/// for a value given some other way than through the editor (a form of a page, the
/// assistant): a text, a number, a Bool, one of a few values, `None`. `None` when it is
/// not so simple: the editor then keeps what it shows.
pub(crate) fn shape_value(s: &S, text: &str) -> Option<Value> {
    let t = text.trim();
    match s {
        S::Text { .. } => Some(Value::String(t.to_string())),
        S::Bool => t.parse::<bool>().ok().map(Value::Bool),
        S::Str { .. } => text_of(t).map(Value::String),
        S::Number { .. } => {
            // `2.5f64`, `2.5f32`, `(2.5).f64`, `3`
            let n = t.strip_suffix("f32").or_else(|| t.strip_suffix("f64")).unwrap_or(t);
            let n = n.strip_suffix('.').unwrap_or(n);
            let n = n.strip_prefix('(').and_then(|x| x.strip_suffix(')')).unwrap_or(n);
            crate::values::plain_number(n)?;
            // beyond what a browser's numbers keep, the digits are a text
            Some(match serde_json::from_str::<Value>(n) {
                Ok(v @ Value::Number(_)) if n.trim_start_matches('-').len() < 16 => v,
                _ => Value::String(n.to_string()),
            })
        }
        S::Values(values) => {
            let k = values.iter().position(|x| x == t)?;
            Some(match vals(values) {
                Vals::Range(..) | Vals::Ints => serde_json::from_str(t).ok()?,
                Vals::Strs(texts) => Value::String(texts[k].clone()),
                Vals::Labels => Value::String(t.to_string()),
            })
        }
        S::Optional(x) => match t {
            "None" => Some(Value::Null),
            _ => shape_value(x, t).map(|v| serde_json::json!({ "some": v })),
        },
        _ => None,
    }
}

/// A Rust type for an input of the program that no struct Rust sees takes
/// (`graph_codegen::runner::rust_type`).
pub(crate) fn rust_type(s: &S, hint: &str, decls: &mut Vec<(String, String)>) -> (String, bool) {
    graph_codegen::runner::rust_type(s, hint, decls)
}
