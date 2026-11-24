//! The Inputs pane's editors as graph-ui schemas. The page has one renderer, over
//! `graph_ui::Ui`; an input of the program is described by the compiler (`InputShape`),
//! which is turned into a `Ui` here, and what the page sends back (a value in the `Ui`'s
//! JSON form) is written in the language here, to be given to the program.

use graph_compiler::book::view::InputShape as S;
use graph_ui::{Json, Ui};
use serde_json::Value;

/// What a choice of values (`InputShape::Values`) is to the page.
enum Vals {
    /// Whole numbers, each once, `min ..= max` with none left out: a number in bounds.
    Range(i128, i128),
    /// Whole numbers.
    Ints,
    /// Texts: each as the text itself (the page shows it quoted).
    Strs(Vec<String>),
    /// Anything else (tags, a mix): each by how the language writes it.
    Labels,
}

/// The text a text literal of the language writes (`"a\"b"` is `a"b`).
fn text_of(literal: &str) -> Option<String> {
    use graph_syntax::book::ExprKind;
    match graph_syntax::book::parse_expr_str(literal).ok()?.kind {
        ExprKind::Text(t) => Some(t),
        _ => None,
    }
}

fn vals(values: &[String]) -> Vals {
    let ints: Option<Vec<i128>> = values.iter().map(|v| v.parse().ok()).collect();
    if let Some(ints) = ints.filter(|i| !i.is_empty()) {
        let (min, max) = (*ints.iter().min().unwrap(), *ints.iter().max().unwrap());
        let mut sorted = ints.clone();
        sorted.sort();
        sorted.dedup();
        return if sorted.len() == ints.len() && max - min + 1 == ints.len() as i128 {
            Vals::Range(min, max)
        } else {
            Vals::Ints
        };
    }
    let strs: Option<Vec<String>> = values.iter().map(|v| text_of(v)).collect();
    match strs.filter(|s| !s.is_empty()) {
        Some(s) => Vals::Strs(s),
        None => Vals::Labels,
    }
}

/// The names the alternatives of a choice of structs are picked by: each struct's name, or
/// `alternative k`; a name used twice gets its place too.
fn choice_labels(alts: &[S]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (k, a) in alts.iter().enumerate() {
        let name = match a {
            S::Struct { name: Some(n), .. } => n.clone(),
            _ => format!("alternative {}", k + 1),
        };
        out.push(if out.contains(&name) { format!("{name} ({})", k + 1) } else { name });
    }
    out
}

/// An alternative that is one value is all said by its name: nothing more to give.
fn one_value(s: &S) -> Option<&String> {
    match s {
        S::Values(v) if v.len() == 1 => v.first(),
        _ => None,
    }
}

/// The editor of an input, as a graph-ui schema.
pub(crate) fn shape_ui(s: &S) -> Ui {
    let b = |s: &S| Box::new(shape_ui(s));
    match s {
        S::Text { set, .. } => Ui::Expr { set: set.clone() },
        S::Bool => Ui::Bool,
        S::Str { set, .. } => Ui::Str {
            // a set that is one regex and nothing more is the pattern
            pattern: set.strip_prefix("r\"").and_then(|r| r.strip_suffix('"')).filter(|r| !r.contains('"')).map(str::to_string),
        },
        S::Number { set, float: Some(_), .. } => Ui::Float { ty: set.clone() },
        S::Number { set, whole: true, min, max, .. } => Ui::Int { ty: set.clone(), min: min.clone(), max: max.clone() },
        S::Number { set, .. } => Ui::Ratio { ty: set.clone() },
        S::Values(values) => match vals(values) {
            Vals::Range(min, max) => Ui::int("", min, max),
            Vals::Ints => Ui::OneOf {
                of: Box::new(Ui::Int { ty: String::new(), min: None, max: None }),
                values: values.iter().map(|v| Json::Num(v.clone())).collect(),
            },
            Vals::Strs(texts) => Ui::OneOf {
                of: Box::new(Ui::Str { pattern: None }),
                values: texts.into_iter().map(Json::Str).collect(),
            },
            Vals::Labels => Ui::Enum {
                name: String::new(),
                variants: values.iter().map(|v| (v.clone(), Ui::Unit)).collect(),
            },
        },
        S::Either(alts) => Ui::Enum {
            name: String::new(),
            variants: alts
                .iter()
                .map(|(label, a)| (label.clone(), if one_value(a).is_some() { Ui::Unit } else { shape_ui(a) }))
                .collect(),
        },
        S::Optional(x) => Ui::Option(b(x)),
        S::List { member, max } => Ui::List { item: b(member), min: None, max: max.map(|m| m as u64) },
        S::Tuple(items) => Ui::Tuple(items.iter().map(shape_ui).collect()),
        S::Struct { name, fields } => Ui::Struct {
            name: name.clone().unwrap_or_default(),
            fields: fields.iter().map(|(f, x)| (f.clone(), shape_ui(x))).collect(),
        },
        S::Choice { alts, .. } => Ui::Enum {
            name: String::new(),
            variants: choice_labels(alts).into_iter().zip(alts.iter().map(shape_ui)).collect(),
        },
        S::Map { key, value } => Ui::Map { key: b(key), value: b(value) },
        S::SetData { member } => Ui::Set { item: b(member) },
    }
}

/// The schema as the page reads it.
pub(crate) fn ui_json(s: &S) -> Value {
    serde_json::from_str(&shape_ui(s).to_json().to_string()).unwrap_or(Value::Null)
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
            Ok(format!("{{ k: v for [k, v] in [{}] }}", pairs.join(", ")))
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
            Ok(format!("{{ m: None for m in [{}] }}", parts.join(", ")))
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
            // `(2.5).float`, `2.5.float32`, `3`
            let n = t.strip_suffix(".float32").or_else(|| t.strip_suffix(".float")).unwrap_or(t);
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

/// A Rust type for an input of the program that no exported struct takes, so that the
/// generated runner cell can have it as a parameter: `(type, whether it has a Default)`.
/// Its JSON form (graph-ui) is the form `shape_ui`'s editor writes, so the value the page
/// holds is given both to the runner and to the program. Enums and structs it needs are
/// added to `decls`, named after `hint`. A set with no such type is `Written`: the value
/// as text in the language.
pub(crate) fn rust_type(s: &S, hint: &str, decls: &mut Vec<(String, String)>) -> (String, bool) {
    const WRITTEN: &str = "graph_ui::Written";
    let ident = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !t.starts_with(|c: char| c.is_ascii_digit());
    let field = |f: &str| match f {
        "type" | "match" | "struct" | "enum" | "fn" | "impl" | "mod" | "use" | "let" | "loop" | "move" | "ref" | "trait" | "where" | "while" | "for" | "in" | "if" | "else" | "const" | "static" | "pub" | "as" | "dyn" | "async" | "await" | "break" | "continue" | "return" | "true" | "false" | "unsafe" | "extern" | "box" | "do" | "try" | "yield" | "macro" | "final" | "override" | "priv" | "typeof" | "unsized" | "virtual" | "become" | "abstract" => format!("r#{f}"),
        _ => f.to_string(),
    };
    let camel = |t: &str| -> String {
        let mut out = String::new();
        for part in t.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()) {
            let mut cs = part.chars();
            out.extend(cs.next().map(|c| c.to_ascii_uppercase()));
            out.push_str(cs.as_str());
        }
        if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
            out.insert(0, 'T');
        }
        out
    };
    // a declaration under a name no other one has (the same one twice is one)
    fn declare(decls: &mut Vec<(String, String)>, want: String, body: impl Fn(&str) -> String) -> String {
        let mut name = want.clone();
        let mut k = 1;
        loop {
            let text = body(&name);
            match decls.iter().find(|(n, _)| *n == name) {
                Some((_, t)) if *t == text => return name,
                Some(_) => {
                    k += 1;
                    name = format!("{want}{k}");
                }
                None => {
                    decls.push((name.clone(), text));
                    return name;
                }
            }
        }
    }
    match s {
        S::Bool => ("bool".into(), true),
        S::Str { .. } => ("String".into(), true),
        S::Number { float: Some(k), .. } => (if *k == "Float32" { "f32" } else { "f64" }.into(), true),
        S::Number { whole: true, min, max, .. } => {
            let fits = |x: &Option<String>| x.as_ref().is_none_or(|x| x.parse::<i64>().is_ok());
            (if fits(min) && fits(max) && (min.is_some() || max.is_some()) { "i64" } else { "i128" }.into(), true)
        }
        S::Values(values) => match vals(values) {
            Vals::Range(..) | Vals::Ints => ("i64".into(), true),
            Vals::Strs(_) => ("String".into(), true),
            Vals::Labels if values.iter().all(|v| ident(v)) && values.len() > 1 => {
                let name = declare(decls, camel(hint), |n| {
                    let vs: Vec<String> = values.iter().enumerate().map(|(k, v)| format!("    {}{v},\n", if k == 0 { "#[default]\n    " } else { "" })).collect();
                    format!("#[derive(Interface, Clone, Debug, Default, PartialEq)]\npub enum {n} {{\n{}}}\n", vs.concat())
                });
                (name, true)
            }
            // (a mix of values: each is picked by how the language writes it)
            Vals::Labels => ("String".into(), true),
        },
        S::Optional(x) => (format!("Option<{}>", rust_type(x, hint, decls).0), true),
        S::List { member, .. } | S::SetData { member } => (format!("Vec<{}>", rust_type(member, hint, decls).0), true),
        S::Map { key, value } => (
            format!("Vec<({}, {})>", rust_type(key, &format!("{hint}_key"), decls).0, rust_type(value, &format!("{hint}_value"), decls).0),
            true,
        ),
        S::Tuple(items) if (1..=8).contains(&items.len()) => {
            let mut all_default = true;
            let parts: Vec<String> = items
                .iter()
                .enumerate()
                .map(|(k, x)| {
                    let (t, d) = rust_type(x, &format!("{hint}_{}", k + 1), decls);
                    all_default &= d;
                    format!("{t},")
                })
                .collect();
            (format!("({})", parts.join(" ")), all_default)
        }
        S::Struct { name, fields } if fields.iter().all(|(f, _)| ident(f)) => {
            let mut all_default = true;
            let parts: Vec<String> = fields
                .iter()
                .map(|(f, x)| {
                    let (t, d) = rust_type(x, &format!("{hint}_{f}"), decls);
                    all_default &= d;
                    format!("    pub {}: {t},\n", field(f))
                })
                .collect();
            let derive = if all_default { "Interface, Clone, Debug, Default" } else { "Interface, Clone, Debug" };
            let want = name.clone().filter(|n| ident(n)).map(|n| camel(&n)).unwrap_or_else(|| camel(hint));
            let name = declare(decls, want, |n| format!("#[derive({derive})]\npub struct {n} {{\n{}}}\n", parts.concat()));
            (name, all_default)
        }
        S::Choice { alts, .. } if choice_labels(alts).iter().all(|l| ident(l)) && alts.iter().all(|a| matches!(a, S::Struct { fields, .. } if fields.iter().all(|(f, _)| ident(f)))) => {
            let labels = choice_labels(alts);
            let variants: Vec<String> = alts
                .iter()
                .zip(&labels)
                .map(|(a, l)| {
                    let S::Struct { fields, .. } = a else { return String::new() };
                    let fs: Vec<String> = fields.iter().map(|(f, x)| format!("{}: {}", field(f), rust_type(x, &format!("{hint}_{l}_{f}"), decls).0)).collect();
                    format!("    {l} {{ {} }},\n", fs.join(", "))
                })
                .collect();
            let name = declare(decls, camel(hint), |n| format!("#[derive(Interface, Clone, Debug)]\npub enum {n} {{\n{}}}\n", variants.concat()));
            (name, false)
        }
        _ => (WRITTEN.into(), true),
    }
}
