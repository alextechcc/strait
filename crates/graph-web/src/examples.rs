//! The examples the page can type into the REPL: the book's case studies and a few short
//! examples of its sections. They are part of the program (no file is read while it runs).
//!
//! Loading one types its statements, one line each, as if the visitor had typed them: each
//! goes through `/api/line`, so it can be taken back with `:undo` or `:drop`, and the session
//! is the same as if it had been typed.

/// One example: a name for the menu, where it comes from, and its statements in order.
pub struct Example {
    pub id: &'static str,
    pub title: &'static str,
    pub source: &'static str,
    /// What was left out, and why (empty when nothing was).
    pub dropped: &'static str,
}

const UNITS: &str = include_str!("../../graph/examples/units_book/units.graph");
const SENSOR_UNITS: &str = include_str!("../../graph/examples/sensor/units.graph");
const SENSOR: &str = include_str!("../../graph/examples/sensor/sensor.graph");
const PLAIN_PAGE: &str = include_str!("../examples/plain_page.graph");
const PAGE: &str = include_str!("../../graph/examples/reactive_page/page.graph");

const ROOM: &str = "Room:    { w: Int32, h: Int32, area: w * h };
kitchen: Room & { w: 3, h: 4 };
size:    kitchen.area;
wide:    Room & { w: 10 };
";

const SHAPES: &str = "HasArea: { area: Float64 };
Circle:  { r: Float64, area: r * r * 3.0 };
Square:  { side: Float64, area: side * side };
measure: { shape: HasArea, twice: shape.area * 2.0 };
m1: (measure & { shape: Circle & { r: 1.float } }).twice;
c: Circle & { r: 1.float };
kind: match c {
    Circle => \"circle\",
    Square => \"square\",
};
";

const FACT: &str = "fact: { n: Nat, value: Int & match n {
    0 | 1   => 1,
    m & > 1 => m * (fact & { n: m - 1 }).value,
} };
f5: (fact & { n: 5 }).value;
facts: [1, ..[facts[n - 1] * n for n in 1..10]];
";

const VEC2: &str = "Vec2: { x: Rational, y: Rational };
Vec2: { add: { left: _, right: _, value: match [left, right] {
    [a & Vec2, b & Vec2] => Vec2 & { x: a.x + b.x, y: a.y + b.y },
} } };
p: Vec2 & { x: 1, y: 2 };
q: p + p;
";

const WORDS: &str = "Word: Str & r\"[a-z]+\";
name: \"ada\";
ok: name is r\"[a-z]+\";
shout: name is Word;
small: 3 is < 4;
";

const RANKS: &str = "names: [\"cy\", \"ann\", \"bo\"];
ranked: [[i, n] for [i, n] in names.sorted.enumerated];
place: { [n, i] for [i, n] in names.enumerated };
first: ranked[0];
";

const INPUTS: &str = "tag Small;
tag Large;
Item: { name: Str, qty: Int32 & >= 1 };
Circle: { kind: \"circle\", r: Float64 };
Square: { kind: \"square\", side: Float64 };
Prices: { [k, v] for [k, v] in [[Str, Int32] for _ in Finite] };

order: {
    id:     Int32 & > 0,
    code:   Str & r\"[A-Z]{3}\",
    note:   Str | None,
    size:   Small | Large,
    shape:  Circle | Square,
    prices: Prices & {},
    rush:   Bool,
    items:  [Item for _ in Finite] & { len: <= 4 },
    count:  items.len,
    label:  (format & { text: \"{} x{}\", with: [code, count] }).value,
};
";

/// The examples, in the order of the menu.
pub const EXAMPLES: &[Example] = &[
    Example { id: "units", title: "Units (section 11)", source: UNITS, dropped: "" },
    Example {
        id: "sensor",
        title: "A sensor (section 14)",
        source: "",
        dropped: "`include \"units.graph\"` (its units are typed first instead) and the `export … = graph_std::PoolVec<…>` lines, which name Rust stores and are for `graph!` only",
    },
    Example { id: "plain-page", title: "Plain reactive HTML (inputs and outputs)", source: PLAIN_PAGE, dropped: "" },
    Example { id: "page", title: "A reactive page (section 15)", source: PAGE, dropped: "" },
    Example { id: "room", title: "Room and kitchen (section 3)", source: ROOM, dropped: "" },
    Example { id: "shapes", title: "Circle, Square and match (section 5)", source: SHAPES, dropped: "" },
    Example { id: "fact", title: "fact, a struct that combines with itself (section 8)", source: FACT, dropped: "" },
    Example { id: "vec2", title: "Vec2 and `+` (section 9)", source: VEC2, dropped: "" },
    Example { id: "words", title: "Regexes and `is` (sections 2 and 5)", source: WORDS, dropped: "" },
    Example { id: "inputs", title: "Inputs of many shapes (the Runtime pane)", source: INPUTS, dropped: "" },
    Example { id: "ranks", title: "`for` with `enumerated` (sections 7 and 10)", source: RANKS, dropped: "" },
];

/// The cells an example is typed into: one for each block of the source (statements not
/// parted by an empty line), each holding its statements as written, comments taken out.
pub fn example_cells(id: &str) -> Option<Vec<String>> {
    let ex = EXAMPLES.iter().find(|e| e.id == id)?;
    let groups = match id {
        // the sensor's units, then its own statements, without what only `graph!` reads
        "sensor" => {
            let mut v = statements(SENSOR_UNITS);
            let k = v.last().map_or(0, |x| x.0 + 1);
            v.extend(
                statements(SENSOR)
                    .into_iter()
                    .filter(|(_, s)| !s.starts_with("include ") && !s.starts_with("export "))
                    .map(|(g, s)| (g + k, s)),
            );
            v
        }
        _ => statements(ex.source),
    };
    let mut cells: Vec<(usize, String)> = Vec::new();
    for (g, st) in groups {
        match cells.last_mut() {
            Some((lg, c)) if *lg == g => {
                c.push('\n');
                c.push_str(&st);
            }
            _ => cells.push((g, st)),
        }
    }
    Some(cells.into_iter().map(|(_, c)| c).collect())
}

/// A program's statements, in order, each with the number of its block (blocks are parted by
/// an empty line): `//` comments taken out (outside texts), split at each `;` outside
/// brackets and texts.
pub fn statements(src: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth: i32 = 0;
    let mut group = 0;
    let mut blank = false;
    for line in src.lines() {
        if line.trim().is_empty() {
            if depth == 0 && cur.trim().is_empty() {
                blank = true;
            }
            continue;
        }
        let mut in_str = false;
        let mut esc = false;
        let cs: Vec<char> = line.chars().collect();
        let mut i = 0;
        let mut kept = String::new();
        while i < cs.len() {
            let c = cs[i];
            if in_str {
                kept.push(c);
                if esc {
                    esc = false;
                } else if c == '\\' {
                    esc = true;
                } else if c == '"' {
                    in_str = false;
                }
                i += 1;
                continue;
            }
            if c == '/' && cs.get(i + 1) == Some(&'/') {
                break;
            }
            match c {
                '"' => in_str = true,
                '{' | '[' | '(' => depth += 1,
                '}' | ']' | ')' => depth -= 1,
                _ => {}
            }
            kept.push(c);
            if c == ';' && depth == 0 {
                let s = if cur.is_empty() {
                    kept.trim().to_string()
                } else {
                    format!("{cur}\n{}", kept.trim_end())
                };
                if !s.trim().is_empty() {
                    if blank && !out.is_empty() {
                        group += 1;
                    }
                    blank = false;
                    out.push((group, s.trim().to_string()));
                }
                cur.clear();
                kept.clear();
            }
            i += 1;
        }
        if !kept.trim().is_empty() {
            if !cur.is_empty() {
                cur.push('\n');
            }
            cur.push_str(kept.trim_end());
        }
    }
    let s = cur.trim();
    if !s.is_empty() {
        if blank && !out.is_empty() {
            group += 1;
        }
        out.push((group, s.to_string()));
    }
    out
}
