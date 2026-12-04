//! The Library pane: what the library gives (book section 10), grouped by what it is for,
//! each with what you give, what you read, one line from the book, and an example a visitor
//! can put into a cell. The examples are questions (expressions), so putting one in a cell
//! defines no name and cannot clash with the visitor's own; a test runs every one.

/// One entry of the Library pane.
pub struct Entry {
    pub group: &'static str,
    pub name: &'static str,
    /// What it is a field of, or what you give it.
    pub give: &'static str,
    /// What you read.
    pub read: &'static str,
    /// One line, after the book.
    pub about: &'static str,
    /// A cell that shows it (empty when there is none to run here).
    pub example: &'static str,
}

const fn e(
    group: &'static str,
    name: &'static str,
    give: &'static str,
    read: &'static str,
    about: &'static str,
    example: &'static str,
) -> Entry {
    Entry {
        group,
        name,
        give,
        read,
        about,
        example,
    }
}

/// The groups, in the order the pane shows them.
pub const GROUPS: &[(&str, &str)] = &[
    ("kinds", "Kinds of value"),
    ("numbers", "Numbers"),
    ("texts", "Texts"),
    ("lists", "Lists"),
    ("sets", "Sets, maps and missing values"),
    ("structs", "Structs and comparing"),
    ("templates", "format, Template and Html"),
    ("operators", "Operators"),
    ("stores", "Stores"),
];

#[rustfmt::skip]
pub const ENTRIES: &[Entry] = &[
    // kinds
    e("kinds", "Int32", "", "a whole number from −2³¹ to 2³¹−1", "Also Int8 … Int64 and UInt8 … UInt64; each is Int with bounds.", "Int32"),
    e("kinds", "Int, Nat", "", "any whole number; one at or above 0", "Narrow them with comparisons: `Int: >= 1`.", "(Nat: <= 9)"),
    e("kinds", "Number, Rational", "", "an exact number", "Every number is exact, and no set of numbers rounds: `0.1 + 0.2` is `0.3`.", "0.1 + 0.2"),
    e("kinds", "F64, F32", "", "Rust's f64 and f32", "A value with IEEE arithmetic: `0.1f64 + 0.2f64` rounds; NaN and the infinities are `holds` values.", "0.1f64 + 0.2f64"),
    e("kinds", "Float64, Float32", "", "the numbers an f64 or f32 holds", "Sets of exact numbers: `1.5` is in `Float64`, `0.1` is not.", "1.5 is Float64"),
    e("kinds", "Str", "", "a text", "Narrow it with a regex: `Str: r\"[a-z]+\"`.", "\"ada\" is r\"[a-z]+\""),
    e("kinds", "Id", "", "an id", "Every value `id` makes, of any definition: `{ id: Id }` is any struct with an id of its own.", "None is Id"),
    e("kinds", "Bool", "", "true | false", "", "3 < 4"),
    e("kinds", "a: b, a | b", "two sets", "both; either", "`:` narrows (what is in both), `|` widens (what is in either).", "7 is (Int: > 5)"),
    e("kinds", "is", "a value, a set", "true or false", "Whether the value is in the set.", "\"bo\" is Str"),
    // numbers
    e("numbers", "abs", "a number", "abs", "The number without its sign.", "(2 - 5).abs"),
    e("numbers", "floor, ceil, round", "a number", "floor, ceil, round", "The whole number at or below it, at or above it, nearest it.", "[2.5.floor, 2.5.ceil, 2.4.round]"),
    e("numbers", "f64, f32", "a number", "an F64, an F32", "The nearest value of Rust's f64 or f32 (`2.5f64` is `2.5.f64`).", "1f64 / 3f64"),
    e("numbers", "+ - * / %", "two numbers", "a number", "Arithmetic; `/` of whole numbers is exact.", "[7 + 2, 7 - 2, 7 * 2, 7 / 2, 7 % 2]"),
    e("numbers", "a..b", "two whole numbers", "a list", "The whole numbers from a up to (not including) b.", "0..5"),
    e("numbers", "repr, display", "a number", "a text", "The number written as in the language, and for people.", "[3.repr, 2.5f64.display]"),
    // texts
    e("texts", "len", "a text", "len", "How many characters it has.", "\"hello\".len"),
    e("texts", "trim, upper, lower", "a text", "trim, upper, lower", "Without spaces at either end; in capitals; in small letters.", "\"  two words \".trim.upper"),
    e("texts", "chars", "a text", "chars", "Its characters, each a text.", "\"abc\".chars"),
    e("texts", "int, float", "a text", "int, float", "The number it spells, or NotANumber.", "[\"42\".int, \"x\".int]"),
    e("texts", "split[by]", "a text, a text", "a list of texts", "Cuts the text at each `by`, from the left, as Rust's split.", "\"a b c\".split[\" \"]"),
    e("texts", "split", "text, by", "parts", "Cuts text at each `by`, from the left, as Rust's split (the member `split[by]` of a text reads this).", "(split: { text: \"a b c\", by: \" \" }).parts"),
    e("texts", "lines", "a text", "lines", "Its lines, as Rust's lines.", "\"one\\ntwo\\n\".lines"),
    e("texts", "trimmed", "a text", "trimmed", "Without white space at either end.", "\"  two words \".trimmed"),
    e("texts", "number", "a text", "a number or None", "The number it spells, or None.", "[\"-2.5\".number, \"x\".number or 0]"),
    e("texts", "join", "parts, by", "text", "Writes texts one after another with `by` between.", "(join: { parts: [\"a\", \"b\"], by: \", \" }).text"),
    e("texts", "replace", "text, this, with", "text_after", "Every `this` in text written as `with`.", "(replace: { text: \"a-b-c\", this: \"-\", with: \"+\" }).text_after"),
    e("texts", "regex  r\"…\"", "", "a set of texts", "A regex is the set of texts it matches.", "\"ABC\" is r\"[A-Z]{3}\""),
    // lists
    e("lists", "first, rest, len", "a list", "first, rest, len", "A list's own fields; `first` needs a list known not to be empty.", "[4, 5, 6].rest"),
    e("lists", "xs[i]", "a list, a position", "a member", "The member at position i, counting from 0.", "[\"a\", \"b\", \"c\"][1]"),
    e("lists", "sum, min, max", "a list (not empty)", "sum, min, max", "The members added; the least; the greatest.", "[[4, 9, 1].sum, [4, 9, 1].min, [4, 9, 1].max]"),
    e("lists", "sorted, reversed", "a list", "sorted, reversed", "In the order the members' cmp gives; last to first.", "[3, 1, 2].sorted"),
    e("lists", "enumerated", "a list", "enumerated", "Each member with its position: [[0, a], [1, b], …].", "[\"cy\", \"ann\"].enumerated"),
    e("lists", "pairs", "a list", "pairs", "Each member with the one after it.", "[b - a for [a, b] in [1, 4, 9].pairs]"),
    e("lists", "product", "a list", "product", "The members multiplied; 1 for an empty list.", "[3, 4, 5].product"),
    e("lists", "distinct", "a list", "distinct", "Each member once, where it first appears, in order.", "[3, 4, 3, 5].distinct"),
    e("lists", "take[n], drop[n]", "a list, a whole number", "a list", "The first n members; the members after them (fewer when the list is short).", "[[5, 6, 7].take[2], [5, 6, 7].drop[2]]"),
    e("lists", "count[x], counts", "a list", "count, counts", "How many members are == x; each member with how many times, `[member, count]` in the order they first appear.", "[\"a\", \"b\", \"a\"].counts"),
    e("lists", "sorted_by[key], min_by[key], max_by[key]", "a list, a rule", "a list; a member", "Sorted by each member's key; the member with the least, the greatest key. `key` is a rule named first: `size[w: Str]: w.len;` then `words.sorted_by[size]`.", ""),
    e("lists", "is_unique", "a list", "is_unique", "true when no two members are == (a list with no repeat: `ids.is_unique: true`).", "[[3, 1, 2].is_unique, [3, 1, 3].is_unique]"),
    e("lists", "[… for … in …]", "a list", "a list", "Change or choose members (there is no map or filter).", "[x * x for x in 1..6]"),
    e("lists", "[a, ..r]", "a first member, a list", "a list", "A list made from a first member and the rest.", "[0, ..[1, 2]]"),
    e("lists", "zip[{ left, right }]", "two lists", "a list", "The members of the two side by side, as long as the shorter.", "zip[{ left: [1, 2, 3], right: [\"a\", \"b\"] }]"),
    e("lists", "List, NonEmpty", "", "every list; a list not empty", "A list is a record with entries at `0..len`; `xs: NonEmpty` says xs is not empty.", "[1] is NonEmpty"),
    // sets, maps, missing
    e("sets", "in", "a list", "a set held as data", "The set of the list's members, each once.", "\"ann\" is in [\"ann\", \"bo\"]"),
    e("sets", "members, len", "a set made from a list", "members, len", "Its members as a list, each once; how many there are.", "(in [\"ann\", \"bo\", \"ann\"]).len"),
    e("sets", "name[k for …]: v", "[key, value] pairs", "a map, or NotUnique", "A value with an entry for each pair, written after its name; read `m[k] or d`.", "{ self[k for [k, v] in [[\"a\", 1], [\"b\", 2]]]: v }"),
    e("sets", "Map", "a value with entries", "keys, values, len", "Its keys and values in key order, and how many it has.", "(Map: { self[k for [k, v] in [[\"b\", 2], [\"a\", 1]]]: v }).keys"),
    e("sets", "T | None", "", "a value that may be missing", "A set with None in it; `match` tells them apart.", "match 3 { None => 0, n => n + 1 }"),
    e("sets", "ids", "", "None, Missing, NotANumber, NotUnique, Less, Same, Greater, Unordered", "Each a value unique to where it is written. Write your own with `Name: id;`.", "Missing"),
    // structs and comparing
    e("structs", "S: { … }", "a struct, fields", "a struct with more known", "Narrowing a struct gives it values: running is giving more.", "({ w: Int32, h: Int32, area: w * h }: { w: 3, h: 4 }).area"),
    e("structs", "s.fields", "a struct", "its fields as entries", "Walked as [name, value] pairs, beyond what every struct has (no self); `s.fields[k] or d` reads one by a name worked out.", "[[k, v] for [k, v] in { a: 1, b: 2 }.fields]"),
    e("structs", "same", "a, b", "value", "Whether two values are the same, data field by data field.", "(same: { a: { x: 1 }, b: { x: 1 } }).value"),
    e("structs", "Equatable", "a set to narrow by", "values == answers", "Everything operators.eq has a rule for: numbers, texts, Bools, ids, lists, floats, and a struct a rule is about.", "\"a\" is Equatable"),
    e("structs", "equal_by_fields", "a pair, { left, right }", "true or false", "== that compares two structs' data fields one by one, for a rule: `operators.eq[pair: { left: P, right: P }]: equal_by_fields[pair];`.", "equal_by_fields[{ left: { x: 1 }, right: { x: 1 } }]"),
    e("structs", "ordered_by_fields", "a pair, { left, right }", "Less, Same, Greater, Unordered", "The order of two structs by their data fields one by one, for a rule of operators.cmp.", "ordered_by_fields[{ left: { x: 1 }, right: { x: 2 } }]"),
    e("structs", "== < <= > >=", "two values", "true or false", "Comparisons read the tables operators.eq and operators.cmp at the pair.", "[2 == 2, \"a\" < \"b\"]"),
    e("structs", "order[{ a, b }]", "a pair, { a, b }", "Less, Same, Greater or Unordered", "Which of two values comes first.", "order[{ a: 1, b: 2 }]"),
    e("structs", "match", "a value, arms", "the arm's value", "The arm whose pattern the value is in; the arms cover everything it can be.", "match 5 { 0 => \"none\", n: > 3 => \"many\", _ => \"few\" }"),
    // templates
    e("templates", "format", "text, with", "value", "Rust's format!: `{}` reads display, `{:?}` reads repr.", "(format: { text: \"{} of {:?}\", with: [2, \"three\"] }).value"),
    e("templates", "Template", "template, values", "text", "A text with holes: what `f\"…\"` is. A `Str`, the text its parts write (`text`), with its parts kept, `template` and `values`.", "f\"{2 * 3} + {1 + 1}\".template"),
    e("templates", "Html", "template, values", "html, display", "HTML with holes (`Html: f\"…\"`), markup and no `Str`: the notebook shows it as a page; each text in a hole is escaped, and an Html in a hole is put in as it is.", "(Html: f\"<b>{1 + 1}</b> world\").html"),
    e("templates", "repr, display", "any value", "a text", "How `{:?}` and `{}` write a value; a struct may give its own.", "[1, \"x\"].repr"),
    // operators
    e("operators", "add, sub, mul, div, rem", "a struct gives them", "x + y …", "Give a struct `add` (with left, right and value) and `+` works on it.", ""),
    e("operators", "eq, cmp", "a struct gives them", "x == y, x < y", "What comparing two of your values means.", ""),
    e("operators", "_ => never", "the last arm", "no value", "An operator has no value for the pairs it does not know, so the other side may answer: `a * b` is `((a.mul | b.mul): { left: a, right: b }).value`.", ""),
    // stores
    e("stores", "Name.build.rust: \"rust::Path\";", "a set, a Rust type", "", "Keeps a set's values in your own Rust store (for graph!, not this page).", ""),
    e("stores", "List → Vec, maps → HashMap", "", "", "The library's default stores; sets made from a list are a HashSet.", ""),
];

/// The entry that shows `name` (a word of its name: `upper` is in "trim, upper, lower"),
/// preferring one about a value of kind `on` (`text`, `list`, …) when several do.
pub fn entry_for(name: &str, on: Option<&str>) -> Option<&'static Entry> {
    let words = |e: &Entry| -> bool {
        e.name
            .split(|c: char| c == ',' || c.is_whitespace())
            .any(|w| w == name)
    };
    let mut found = ENTRIES.iter().filter(|e| words(e));
    let first = found.next()?;
    let kind = on.map(|k| format!("a {k}"));
    Some(
        std::iter::once(first)
            .chain(found)
            .find(|e| kind.as_deref().is_some_and(|k| e.give.starts_with(k)))
            .unwrap_or(first),
    )
}
