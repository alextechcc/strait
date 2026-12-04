//! `cargo graph html-attributes [--check] [<folder>]`: `html.graph`'s table of the attributes
//! and events HTML knows, generated from the WHATWG standard's index (OPEN_QUESTIONS 133,
//! "Settled while building").
//!
//! The folder (`crates/graph-html` by default) holds the snapshot of the standard in
//! `standard/` (`attributes.tsv`, `events.tsv`, written by `tools/html_standard.py` from the
//! index; `aria.tsv` and `ui-events.tsv`, the few rows two other standards add, written by
//! hand), and `html.graph`, whose lines between [`BEGIN`] and [`END`]
//! are the table. With `--check` nothing is written: when the table is not what the snapshot
//! gives, the file's path is printed and the exit code is 1.
//!
//! What each value the standard words means as a set:
//!
//! - "Boolean attribute": `Bool` (`true` written alone, `false` left out);
//! - keywords (`"lazy"; "eager"`): those texts; "the empty string" among them is `Bool` too
//!   (`true` is the attribute written alone, which is its empty value);
//! - "Valid non-negative integer": `Nat`; "Valid integer": `Int`; "Valid floating-point
//!   number": `Number` (with `"any"` where the standard allows it);
//! - a set of space-separated tokens: `Tokens` (a text, or a list of texts written with a space
//!   between them);
//! - "Text" and "Varies": `Str | Number` (a number is written as its digits);
//! - anything else (a URL, an ID, a MIME type, keywords with a free choice beside them): `Str`.
//!
//! An attribute the standard lists more than once (for other elements) is one entry: on every
//! element any of its rows names, with the set every row allows.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The set of one value as the standard words it, as alternatives of a set.
fn value_set(words: &str) -> Vec<String> {
    let w = words.trim();
    if w == "Boolean attribute" {
        return vec!["Bool".into()];
    }
    if w.contains("space-separated tokens") {
        return vec!["Tokens".into()];
    }
    if w == "Text" || w == "Text*" || w == "Varies*" {
        return vec!["Number".into(), "Str".into()];
    }
    if w.starts_with("Valid non-negative integer") {
        return vec!["Nat".into()];
    }
    if w.starts_with("Valid integer") {
        return vec!["Int".into()];
    }
    if w.starts_with("Valid floating-point number") && !w.starts_with("Valid floating-point numbers") {
        let mut out = vec!["Number".to_string()];
        if w.ends_with("or \"any\"") {
            out.push("\"any\"".into());
        }
        return out;
    }
    // keywords: each part a quoted text, or the empty string
    let parts: Vec<&str> = w.split(';').map(str::trim).filter(|p| !p.is_empty()).collect();
    let keyword = |p: &str| p == "the empty string" || (p.len() >= 2 && p.starts_with('"') && p.ends_with('"') && !p[1..p.len() - 1].contains('"'));
    if !parts.is_empty() && parts.iter().all(|p| keyword(p)) {
        let mut out = Vec::new();
        if parts.contains(&"the empty string") {
            out.push("Bool".to_string());
        }
        out.extend(parts.iter().filter(|p| **p != "the empty string").map(|p| p.to_string()));
        return out;
    }
    vec!["Str".into()]
}

/// Alternatives joined into one set, with those another one holds left out (`Str` holds a
/// keyword, `Tokens` a text, `Number` a whole number).
fn joined(alts: &[String]) -> String {
    let has = |s: &str| alts.iter().any(|a| a == s);
    let order = |a: &String| match a.as_str() {
        "Bool" => 0,
        "Nat" => 1,
        "Int" => 2,
        "Number" => 3,
        "Tokens" => 5,
        "Str" => 6,
        _ => 4,
    };
    let mut kept: Vec<&String> = alts
        .iter()
        .filter(|a| match a.as_str() {
            "Nat" => !has("Int") && !has("Number"),
            "Int" => !has("Number"),
            "Str" => !has("Tokens"),
            "Bool" | "Number" | "Tokens" | "Id" => true,
            _ => !has("Str") && !has("Tokens"),
        })
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    kept.retain(|a| seen.insert(a.as_str()));
    kept.sort_by_key(|a| order(a));
    kept.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" | ")
}

/// The elements a row names: `None` for every element ("HTML elements"), else the tags.
fn elements(words: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for part in words.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        if part == "HTML elements" {
            return None;
        }
        // (a custom element's own attributes are its own: it lists them itself)
        if part.contains("custom element") {
            continue;
        }
        let part = part.split('(').next().unwrap_or(part);
        out.extend(part.split_whitespace().filter(|t| t.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())).map(str::to_string));
    }
    Some(out)
}

/// The rows of a snapshot file: its lines that are not comments, split at tabs.
fn rows(path: &Path) -> Result<Vec<Vec<String>>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| l.split('\t').map(str::to_string).collect())
        .collect())
}

/// The comment lines of a snapshot file (where it was read, and when).
fn source(path: &Path) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(text.lines().take_while(|l| l.starts_with('#')).filter(|l| l.contains("From the") || l.contains("http")).map(|l| l.trim_start_matches('#').trim().to_string()).collect())
}

/// The line the generated table starts after, in `html.graph`.
pub const BEGIN: &str = "// ---- the attributes and events HTML knows (generated) -----------------------------";
/// The line it ends before.
pub const END: &str = "// ---- end of the generated table ----------------------------------------------------";

/// The elements `html.graph` defines, by their tags: the names written `name: Element: {
/// element: "tag" };` (or `VoidElement`), each tag with its names.
fn element_names(library: &str) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in library.lines() {
        let Some((name, rest)) = line.split_once(": ") else { continue };
        let Some(tag) = rest.strip_prefix("Element: { element: \"").or_else(|| rest.strip_prefix("VoidElement: { element: \"")) else { continue };
        let Some(tag) = tag.strip_suffix("\" };") else { continue };
        if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            out.entry(tag.to_string()).or_default().push(name.to_string());
        }
    }
    out
}

/// The name of the rule that types the attributes of the element `tag`: `InputAttributes`.
fn rule_name(tag: &str) -> String {
    let mut cs = tag.chars();
    match cs.next() {
        Some(c) => format!("{}{}Attributes", c.to_ascii_uppercase(), cs.as_str()),
        None => "Attributes".into(),
    }
}

/// A rule over attribute names, field names each typed by its set (`GlobalAttributes: {
/// fields[k: "class" | …]: match k { "class" => Tokens, … } };`, OPEN_QUESTIONS 159).
fn rule(name: &str, sets: &BTreeMap<String, Vec<String>>) -> String {
    let keys: Vec<String> = sets.keys().map(|k| format!("{k:?}")).collect();
    let mut out = format!("{name}: {{ fields[k: {}]: match k {{\n", keys.join(" | "));
    let width = sets.keys().map(|k| k.len() + 2).max().unwrap_or(0);
    for (k, alts) in sets {
        let key = format!("{k:?}");
        out.push_str(&format!("    {key:width$} => {},\n", joined(alts), width = width));
    }
    out.push_str("} };\n");
    out
}

/// The table, from the snapshot in `folder/standard`, for the library `library` (the text of
/// `html.graph`, whose elements are typed).
pub fn generate(folder: &Path, library: &str) -> Result<String, String> {
    let standard = folder.join("standard");
    // name → the elements it is on (None for every element)
    let mut table: BTreeMap<String, Option<Vec<String>>> = BTreeMap::new();
    // the sets of the attributes of every element, and of each element's own
    let mut global: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut own: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    let mut all = rows(&standard.join("attributes.tsv"))?;
    all.extend(rows(&standard.join("aria.tsv"))?);
    for row in all {
        let [name, on, value] = row.as_slice() else {
            return Err(format!("attributes.tsv: a row of {} cells", row.len()));
        };
        let field = name.replace('-', "_");
        let entry = table.entry(field.clone()).or_insert_with(|| Some(Vec::new()));
        match (elements(on), entry) {
            (None, all) => {
                *all = None;
                global.entry(field).or_default().extend(value_set(value));
            }
            (Some(tags), had) => {
                for t in &tags {
                    own.entry(t.clone()).or_default().entry(field.clone()).or_default().extend(value_set(value));
                }
                if let Some(had) = had {
                    had.extend(tags);
                }
            }
        }
    }
    // (until question 136 the language's identity of a value that takes events is its `id` too:
    // an `Id` there is that, and no attribute, `html.graph`'s `attribute_pair`)
    if let Some(id) = global.get_mut("id") {
        id.push("Id".into());
    }
    let mut events: Vec<String> = Vec::new();
    for file in ["events.tsv", "ui-events.tsv"] {
        for row in rows(&standard.join(file))? {
            if row.get(1).map(String::as_str) == Some("HTML elements") {
                events.push(row[0].clone());
            }
        }
    }
    events.sort();
    events.dedup();

    let mut out = String::new();
    out.push_str("// Written by `cargo graph html-attributes` from `standard/`: edit the snapshot or the\n");
    out.push_str("// generator (`crates/cargo-graph/src/html_table.rs`), not these lines.\n");
    for file in ["attributes.tsv", "aria.tsv", "events.tsv", "ui-events.tsv"] {
        for line in source(&standard.join(file))? {
            out.push_str(&format!("// {line}\n"));
        }
    }
    out.push('\n');
    out.push_str("/// The attributes HTML knows, by their field names (`_` for `-`: `accept_charset` is\n");
    out.push_str("/// `accept-charset`), each with the elements it is on (`on`; none for every element). An\n");
    out.push_str("/// element's field named here, for an element it is on, is that attribute (`is_attribute`);\n");
    out.push_str("/// its value is typed by the rules below. A library adds its own with a statement about a\n");
    out.push_str("/// field of it, with the set its values are in (`html_attributes.hx_swap: { set: HxSwap };`,\n");
    out.push_str("/// `htmx.graph`). Event handler content attributes (`onclick`) are none of them: an element\n");
    out.push_str("/// takes the browser's events its `match event` names.\n");
    out.push_str("html_attributes: {\n");
    // (names up to this long are lined up; a longer one is followed by one space)
    let width = 16;
    for (name, on) in &table {
        let label = format!("{name}:");
        match on {
            None => out.push_str(&format!("    {label:width$} {{}},\n", width = width)),
            Some(tags) => {
                let mut tags = tags.clone();
                tags.sort();
                tags.dedup();
                let tags: Vec<String> = tags.iter().map(|t| format!("{t:?}")).collect();
                out.push_str(&format!("    {label:width$} {{ on: [{}] }},\n", tags.join(", "), width = width));
            }
        }
    }
    out.push_str("};\n\n");
    out.push_str("/// The sets of the attributes every element has, a rule over their field names that `Element`\n");
    out.push_str("/// is narrowed by: one outside its set does not build.\n");
    out.push_str(&rule("GlobalAttributes", &global));
    out.push('\n');
    let names = element_names(library);
    for (tag, sets) in &own {
        let Some(defined) = names.get(tag) else { continue };
        let r = rule_name(tag);
        out.push_str(&format!("/// The sets of `{tag}`'s own attributes.\n"));
        out.push_str(&rule(&r, sets));
        for n in defined {
            out.push_str(&format!("{n}: {r};\n"));
        }
        out.push('\n');
    }
    out.push_str("/// The browser's events every HTML element can take (the standard's event handler content\n");
    out.push_str("/// attributes on \"HTML elements\", without `on`, and UI Events' focus events that pass up\n");
    out.push_str("/// to the elements around).\n");
    out.push_str("html_events: [\n");
    let mut line = String::from("   ");
    for e in &events {
        let item = format!(" {e:?},");
        if line.len() + item.len() > 96 {
            out.push_str(&line);
            out.push('\n');
            line = String::from("   ");
        }
        line.push_str(&item);
    }
    out.push_str(&line);
    out.push_str("\n];\n\n");
    Ok(out)
}

pub fn html_attributes(args: &[String]) -> i32 {
    let check = args.iter().any(|a| a == "--check");
    let folders: Vec<&String> = args.iter().filter(|a| *a != "--check").collect();
    let folder = match folders.as_slice() {
        [] => PathBuf::from("crates/graph-html"),
        [f] => PathBuf::from(f),
        _ => {
            eprintln!("usage: cargo graph html-attributes [--check] [<folder>]");
            return 2;
        }
    };
    let path = folder.join("html.graph");
    let library = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{}: {e}", path.display());
            return 1;
        }
    };
    let text = match generate(&folder, &library) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let (Some(begin), Some(end)) = (library.find(BEGIN), library.find(END)) else {
        eprintln!("{}: no lines `{BEGIN}` and `{END}` to write the table between", path.display());
        return 1;
    };
    let start = begin + BEGIN.len() + 1;
    if library.get(start..end) == Some(text.as_str()) {
        return 0;
    }
    let text = format!("{}{text}{}", &library[..start], &library[end..]);
    if check {
        println!("{}", path.display());
        return 1;
    }
    if let Err(e) = std::fs::write(&path, &text) {
        eprintln!("{}: {e}", path.display());
        return 1;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_as_sets() {
        assert_eq!(joined(&value_set("Boolean attribute")), "Bool");
        assert_eq!(joined(&value_set("\"lazy\"; \"eager\"")), "\"lazy\" | \"eager\"");
        assert_eq!(joined(&value_set("\"until-found\"; \"hidden\"; the empty string")), "Bool | \"until-found\" | \"hidden\"");
        assert_eq!(joined(&value_set("\"any\"; \"closerequest\"; \"none\";")), "\"any\" | \"closerequest\" | \"none\"");
        assert_eq!(joined(&value_set("Valid non-negative integer greater than zero")), "Nat");
        assert_eq!(joined(&value_set("Valid floating-point number greater than zero, or \"any\"")), "Number | \"any\"");
        assert_eq!(joined(&value_set("Set of space-separated tokens")), "Tokens");
        assert_eq!(joined(&value_set("Text*")), "Number | Str");
        assert_eq!(joined(&value_set("\"toggle-popover\"; \"close\"; a custom command keyword")), "Str");
        let mut both = value_set("Valid integer");
        both.extend(value_set("Valid floating-point number*"));
        assert_eq!(joined(&both), "Number");
    }

    #[test]
    fn elements_of_a_row() {
        assert_eq!(elements("HTML elements"), None);
        assert_eq!(elements("audio; video img;"), Some(vec!["audio".into(), "video".into(), "img".into()]));
        assert_eq!(elements("canvas; source (in picture); video"), Some(vec!["canvas".into(), "source".into(), "video".into()]));
        assert_eq!(elements("button; input; form-associated custom elements"), Some(vec!["button".into(), "input".into()]));
    }
}
