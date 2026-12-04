//! The layout of a program's text (book: Style), written by one rule so that every program
//! reads the same: `format` takes a program's text and gives it back laid out. Layout never
//! changes what a program means (the parser reads no rule from spacing, and a comma before a
//! closing bracket is the same as none); `same_meaning` checks that of two texts.
//!
//! The rule, in short:
//!
//! - A statement, or a bracket, that fits on its line (at most `WIDTH` characters) stays on
//!   it. One that does not is opened at the end of its line: its members a line each, one
//!   level (four spaces) in, each with a comma after it, and the closing bracket alone at the
//!   indentation of the line that opened it.
//! - A bracket that holds one member that ends in a bracket of its own (`{ body: [ … ] }`,
//!   `(join: { … }).text`) is not opened on a line of its own: the inner bracket is, and the
//!   two close together (`] }`, `}).text`).
//! - A walk (`[x for x in xs]`) that does not fit puts what it writes on one line and its
//!   `for` parts on the next, or, when they do not fit there, each `for` (a walk inside a
//!   walk) on a line of its own.
//! - Members that are each one line and stand one under the other (no empty line or comment
//!   between them) have the values after their `name:`, or the results after their `=>`, in
//!   one column; so do their comments at the end of the line, and those of statements.
//! - Comments, the empty lines between statements and members (one at most), and the
//!   statements' order are kept as written. Spacing inside a line is kept, except that `:`
//!   and `,` have no space before and one after, `=>` a space each side, and braces a space
//!   inside (`{ x }`), other brackets none.
//!
//! A text that cannot be read as brackets that close (an unclosed `{`, a text not ended) is
//! given back as it is.

/// The width of a line, its comment included (book: Style).
pub const WIDTH: usize = 90;

/// The program's text laid out at `WIDTH`.
pub fn format(src: &str) -> String {
    format_width(src, WIDTH)
}

/// The program's text laid out at `width`; as it is when it cannot be read as brackets.
pub fn format_width(src: &str, width: usize) -> String {
    format_tokens(src, width, true)
}

/// A definition laid out at `width` to be read beside its docs (the Docs panel, a hover
/// card): its comments left out, no line end after its last line.
pub fn layout(src: &str, width: usize) -> String {
    format_tokens(src, width, false).trim_end().to_string()
}

fn format_tokens(src: &str, width: usize, comments: bool) -> String {
    let Some(mut toks) = lex(src) else {
        return src.to_string();
    };
    if !comments {
        // (a comment's line end is the next token's)
        let mut kept: Vec<Tok> = Vec::new();
        let mut lines = 0;
        for t in toks {
            if t.k == K::Comment {
                lines = lines.max(t.lines);
                continue;
            }
            kept.push(Tok { lines: t.lines.max(lines), space: t.space || lines > 0, ..t });
            lines = 0;
        }
        toks = kept;
    }
    let mut p = Parse { toks, at: 0 };
    let Some(top) = p.seq(None) else {
        return src.to_string();
    };
    if p.at != p.toks.len() {
        return src.to_string();
    }
    let mut out = Out {
        width,
        lines: Vec::new(),
        cur: Line::default(),
    };
    out.members(&top, 0, true);
    out.finish()
}

// ---------------------------------------------------------------- tokens

#[derive(Clone, Copy, Debug, PartialEq)]
enum K {
    Open(char),
    Close(char),
    Comma,
    Semi,
    Colon,
    Arrow,
    Atom,
    Comment,
}

#[derive(Clone, Debug)]
struct Tok {
    k: K,
    text: String,
    /// whether space (or a line's end) was written before it
    space: bool,
    /// the lines ended before it
    lines: usize,
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The text's tokens, comments among them; `None` when a text or a raw text is not ended.
fn lex(src: &str) -> Option<Vec<Tok>> {
    let cs: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut space, mut lines) = (0, false, 0);
    // the end of a text that starts at `i` (its `"`), with escapes unless raw
    // (a text with holes, `f"…"`: a text inside a hole, `{(join: { by: ", " })}`, is
    // part of it)
    fn text_end(cs: &[char], i: usize, raw: bool, hashes: usize) -> Option<usize> {
        text_end_holes(cs, i, raw, hashes, false)
    }
    fn text_end_holes(cs: &[char], mut i: usize, raw: bool, hashes: usize, holes: bool) -> Option<usize> {
        i += 1;
        let mut depth = 0usize;
        while i < cs.len() {
            let c = cs[i];
            if !raw && c == '\\' {
                i += 2;
                continue;
            }
            if holes {
                match c {
                    '{' if depth == 0 && cs.get(i + 1) == Some(&'{') => {
                        i += 2;
                        continue;
                    }
                    '{' => depth += 1,
                    '}' if depth > 0 => depth -= 1,
                    '"' if depth > 0 => {
                        i = text_end_holes(cs, i, false, 0, false)?;
                        continue;
                    }
                    _ => {}
                }
            }
            if c == '"' && (0..hashes).all(|h| cs.get(i + 1 + h) == Some(&'#')) {
                return Some(i + 1 + hashes);
            }
            i += 1;
        }
        None
    }
    while i < cs.len() {
        let c = cs[i];
        let next = cs.get(i + 1).copied();
        let push = |k: K, text: String, out: &mut Vec<Tok>, space: &mut bool, lines: &mut usize| {
            out.push(Tok { k, text, space: *space, lines: *lines });
            *space = false;
            *lines = 0;
        };
        if c.is_whitespace() {
            space = true;
            if c == '\n' {
                lines += 1;
            }
            i += 1;
            continue;
        }
        if c == '/' && next == Some('/') {
            let start = i;
            while i < cs.len() && cs[i] != '\n' {
                i += 1;
            }
            let t: String = cs[start..i].iter().collect();
            push(K::Comment, t.trim_end().to_string(), &mut out, &mut space, &mut lines);
            continue;
        }
        if c == '"' {
            let end = text_end(&cs, i, false, 0)?;
            push(K::Atom, cs[i..end].iter().collect(), &mut out, &mut space, &mut lines);
            i = end;
            continue;
        }
        if word_char(c) {
            let start = i;
            while i < cs.len() && word_char(cs[i]) {
                i += 1;
                // a decimal point inside a number (`1.5`, not `1..3`)
                if i + 1 < cs.len()
                    && cs[i] == '.'
                    && cs[i + 1].is_ascii_digit()
                    && cs[start].is_ascii_digit()
                    && cs[start..i].iter().all(|c| c.is_ascii_alphanumeric() || *c == '_')
                {
                    i += 1;
                }
            }
            // a prefixed text: `f"…"`, `r"…"`, `r#"…"#`
            let raw = cs[i - 1] == 'r';
            let mut hashes = 0;
            if raw {
                while cs.get(i + hashes) == Some(&'#') {
                    hashes += 1;
                }
            }
            if cs.get(i + hashes) == Some(&'"') && (hashes == 0 || raw) {
                let holes = !raw && cs[start..i].iter().collect::<String>() == "f";
                let end = text_end_holes(&cs, i + hashes, raw, hashes, holes)?;
                i = end;
            }
            push(K::Atom, cs[start..i].iter().collect(), &mut out, &mut space, &mut lines);
            continue;
        }
        let (k, len) = match c {
            '{' | '[' | '(' => (K::Open(c), 1),
            '}' | ']' | ')' => (K::Close(c), 1),
            ',' => (K::Comma, 1),
            ';' => (K::Semi, 1),
            ':' if next == Some(':') => (K::Atom, 2),
            ':' => (K::Colon, 1),
            '=' if next == Some('>') => (K::Arrow, 2),
            _ => (K::Atom, 1),
        };
        push(k, cs[i..i + len].iter().collect(), &mut out, &mut space, &mut lines);
        i += len;
    }
    Some(out)
}

// ---------------------------------------------------------------- the tree

#[derive(Clone, Debug)]
enum Node {
    Atom(Tok),
    Group(Group),
    /// a comment inside a member, the line going on after it
    Comment(String),
}

#[derive(Clone, Debug, Default)]
struct Group {
    open: char,
    close: char,
    space: bool,
    /// the arms of a `match` (`match x { … }`)
    arms: bool,
    /// a comment at the end of the opening line
    open_comment: Option<String>,
    seq: Seq,
}

/// Members parted by `,` (in brackets) or `;` (statements).
#[derive(Clone, Debug, Default)]
struct Seq {
    members: Vec<Member>,
    /// comments after the last member, each with whether an empty line is before it
    dangling: Vec<(bool, String)>,
}

#[derive(Clone, Debug, Default)]
struct Member {
    /// an empty line before it (or before its first comment)
    blank: bool,
    /// the comments on lines of their own before it, each with whether an empty line is
    /// before it
    lead: Vec<(bool, String)>,
    nodes: Vec<Node>,
    /// whether a `,` or a `;` ended it
    ended: bool,
    /// the comment at the end of its line
    trail: Option<String>,
}

struct Parse {
    toks: Vec<Tok>,
    at: usize,
}

impl Parse {
    /// Members up to the `close` (not taken) or the end; `None` when a bracket does not
    /// match.
    fn seq(&mut self, close: Option<char>) -> Option<Seq> {
        let sep = if close.is_some() { K::Comma } else { K::Semi };
        let mut seq = Seq::default();
        let mut cur = Member::default();
        // the comments read since the last member ended, before anything of the next
        let mut pending: Vec<(usize, String)> = Vec::new();
        let mut just_ended = false;
        loop {
            let Some(t) = self.toks.get(self.at).cloned() else {
                if close.is_some() {
                    return None;
                }
                break;
            };
            match t.k {
                K::Close(c) => {
                    if Some(c) != close {
                        return None;
                    }
                    break;
                }
                K::Comment => {
                    self.at += 1;
                    if t.lines == 0 && just_ended && pending.is_empty() {
                        // at the end of the line of the member just ended
                        if let Some(m) = seq.members.last_mut() {
                            if m.trail.is_none() {
                                m.trail = Some(t.text);
                                continue;
                            }
                        }
                    }
                    if cur.nodes.is_empty() {
                        pending.push((t.lines, t.text));
                    } else {
                        cur.nodes.push(Node::Comment(t.text));
                    }
                }
                k if k == sep => {
                    self.at += 1;
                    cur.ended = true;
                    finish(&mut cur);
                    seq.members.push(std::mem::take(&mut cur));
                    just_ended = true;
                }
                _ => {
                    if cur.nodes.is_empty() {
                        cur.blank = pending.first().map_or(t.lines, |p| p.0) >= 2;
                        cur.lead = pending.drain(..).enumerate().map(|(k, (l, c))| (k > 0 && l >= 2, c)).collect();
                        if !cur.lead.is_empty() {
                            // the empty line between the last comment and the member
                            if t.lines >= 2 {
                                cur.lead.push((true, String::new()));
                            }
                        }
                    }
                    just_ended = false;
                    let node = match t.k {
                        K::Open(o) => {
                            self.at += 1;
                            let open_comment = match self.toks.get(self.at) {
                                Some(c) if c.k == K::Comment && c.lines == 0 => {
                                    self.at += 1;
                                    Some(c.text.clone())
                                }
                                _ => None,
                            };
                            let want = match o {
                                '{' => '}',
                                '[' => ']',
                                _ => ')',
                            };
                            // (the arms of a match: `match` since the last brace before it)
                            let arms = o == '{'
                                && cur
                                    .nodes
                                    .iter()
                                    .rev()
                                    .take_while(|n| !matches!(n, Node::Group(g) if g.open == '{'))
                                    .any(|n| matches!(n, Node::Atom(a) if a.text == "match"));
                            let inner = self.seq(Some(want))?;
                            self.at += 1;
                            Node::Group(Group { open: o, close: want, space: t.space, arms, open_comment, seq: inner })
                        }
                        _ => {
                            self.at += 1;
                            Node::Atom(t)
                        }
                    };
                    cur.nodes.push(node);
                }
            }
        }
        if !cur.nodes.is_empty() {
            finish(&mut cur);
            // comments at its end on lines of their own are after it
            let mut tail = Vec::new();
            while let Some(Node::Comment(_)) = cur.nodes.last() {
                if let Some(Node::Comment(c)) = cur.nodes.pop() {
                    tail.push((false, c));
                }
            }
            tail.reverse();
            seq.members.push(cur);
            seq.dangling.extend(tail);
        }
        seq.dangling.extend(pending.into_iter().enumerate().map(|(k, (l, c))| (k == 0 && l >= 2 || l >= 2, c)));
        Some(seq)
    }
}

/// A member's comment that ends its line before its `,`, as its comment at the end.
fn finish(m: &mut Member) {
    if let Some(Node::Comment(_)) = m.nodes.last() {
        // only one: what was before it on its line is the member's end
        if !matches!(m.nodes.get(m.nodes.len().wrapping_sub(2)), Some(Node::Comment(_))) {
            if let Some(Node::Comment(c)) = m.nodes.pop() {
                m.trail = Some(c);
            }
        }
    }
}

// ---------------------------------------------------------------- flat

fn width(s: &str) -> usize {
    s.chars().count()
}

/// What goes between two nodes on a line.
fn gap(a: &Node, b: &Node) -> &'static str {
    let k = |n: &Node| match n {
        Node::Atom(t) => Some(t.k),
        _ => None,
    };
    match (k(a), k(b)) {
        (_, Some(K::Colon | K::Comma | K::Semi)) => "",
        (Some(K::Arrow), _) | (_, Some(K::Arrow)) => " ",
        (Some(K::Colon | K::Comma | K::Semi), _) => " ",
        _ => match b {
            Node::Atom(t) => if t.space { " " } else { "" },
            Node::Group(g) => if g.space { " " } else { "" },
            Node::Comment(_) => " ",
        },
    }
}

fn flat_nodes(nodes: &[Node]) -> Option<String> {
    let mut s = String::new();
    for (i, n) in nodes.iter().enumerate() {
        if i > 0 {
            s.push_str(gap(&nodes[i - 1], n));
        }
        match n {
            Node::Atom(t) => s.push_str(&t.text),
            Node::Group(g) => s.push_str(&flat_group(g)?),
            Node::Comment(_) => return None,
        }
    }
    Some(s)
}

/// Most arms a `match` laid on one line has.
const ARMS_ON_A_LINE: usize = 2;

fn flat_group(g: &Group) -> Option<String> {
    if g.open_comment.is_some() || !g.seq.dangling.is_empty() {
        return None;
    }
    // (a match of more arms has an arm a line)
    if g.arms && g.seq.members.iter().filter(|m| !m.nodes.is_empty()).count() > ARMS_ON_A_LINE {
        return None;
    }
    let mut parts = Vec::new();
    for m in &g.seq.members {
        if !m.lead.is_empty() || m.trail.is_some() {
            return None;
        }
        if m.nodes.is_empty() {
            continue;
        }
        parts.push(flat_nodes(&m.nodes)?);
    }
    let inner = parts.join(", ");
    Some(if g.open == '{' && !inner.is_empty() {
        format!("{{ {inner} }}")
    } else {
        format!("{}{inner}{}", g.open, g.close)
    })
}

/// Where a member's column splits it: after its `name:` (a name and a `:` first), or before
/// its `=>`; and which of the two.
fn key_of(nodes: &[Node]) -> Option<(usize, bool)> {
    let arrow = nodes.iter().position(|n| matches!(n, Node::Atom(t) if t.k == K::Arrow));
    if let Some(a) = arrow {
        return Some((a, true));
    }
    match nodes {
        // (a name is a word, or quoted: `"data-row": 4`)
        [Node::Atom(n), Node::Atom(c), _, ..]
            if n.k == K::Atom && (n.text.chars().all(word_char) || quoted_name(&n.text)) && c.k == K::Colon =>
        {
            Some((2, false))
        }
        _ => None,
    }
}

/// Whether a token is a quoted name, a text with no escapes in it (`"data-row"`).
fn quoted_name(t: &str) -> bool {
    t.len() >= 2 && t.starts_with('"') && t.ends_with('"') && !t[1..t.len() - 1].contains(['"', '\\'])
}

// ---------------------------------------------------------------- lines

#[derive(Default, Clone)]
struct Line {
    indent: usize,
    code: String,
    comment: Option<String>,
    /// an empty line
    blank: bool,
}

struct Out {
    width: usize,
    lines: Vec<Line>,
    cur: Line,
}

impl Out {
    fn col(&self) -> usize {
        self.cur.indent + width(&self.cur.code)
    }
    fn text(&mut self, s: &str) {
        self.cur.code.push_str(s);
    }
    /// The current line ended (when it holds anything), and a new one begun at `indent`.
    fn newline(&mut self, indent: usize) {
        let l = std::mem::replace(&mut self.cur, Line { indent, ..Line::default() });
        if !l.code.is_empty() || l.comment.is_some() {
            self.lines.push(l);
        }
    }
    fn blank(&mut self) {
        if !self.lines.last().is_some_and(|l| l.blank) && !self.lines.is_empty() {
            self.lines.push(Line { blank: true, ..Line::default() });
        }
    }
    /// A comment on a line of its own.
    fn comment_line(&mut self, indent: usize, c: &str) {
        self.lines.push(Line { indent, code: c.to_string(), ..Line::default() });
    }

    /// The members of a sequence, each on lines of its own at `indent` (statements when
    /// `top`, else a bracket's members, each with a `,` after it).
    fn members(&mut self, seq: &Seq, indent: usize, top: bool) {
        self.members_with(seq, indent, top, true)
    }

    /// `members`, a bracket's each with a `,` after it when `commas` (not in parentheses).
    fn members_with(&mut self, seq: &Seq, indent: usize, top: bool, commas: bool) {
        // a comment at the end of a member's one line that would take the line past the
        // width goes on a line of its own above it (not a doc comment, which is about what
        // follows it)
        let mut own = seq.clone();
        for m in &mut own.members {
            let Some(c) = &m.trail else { continue };
            let Some(f) = flat_nodes(&m.nodes) else { continue };
            let one = indent + width(&f) + 1;
            if one <= self.width && one + 2 + width(c) > self.width && !c.starts_with("///") && !c.starts_with("//!") {
                let c = m.trail.take().unwrap_or_default();
                m.lead.push((false, c));
            }
        }
        let seq = &own;
        // the column of each run of one-line members of the same kind
        let flat: Vec<Option<(String, String, bool)>> = seq
            .members
            .iter()
            .map(|m| {
                let (at, arrow) = key_of(&m.nodes)?;
                let head = flat_nodes(&m.nodes[..at])?;
                let rest = flat_nodes(&m.nodes[at..])?;
                let one = indent + width(&head) + 1 + width(&rest) + usize::from(m.ended || !top);
                // (one too long with no bracket to open, a long text, is one line all the same)
                let groups = m.nodes.iter().any(|n| matches!(n, Node::Group(_)));
                (one <= self.width || !groups).then_some((head, rest, arrow))
            })
            .collect();
        let mut pads = vec![0usize; seq.members.len()];
        let mut i = 0;
        while i < seq.members.len() {
            let Some((_, _, arrow)) = &flat[i] else {
                i += 1;
                continue;
            };
            let mut j = i + 1;
            while j < seq.members.len()
                && !seq.members[j].blank
                && seq.members[j].lead.is_empty()
                && flat[j].as_ref().is_some_and(|f| f.2 == *arrow)
            {
                j += 1;
            }
            if j - i > 1 {
                let most = (i..j).map(|k| width(&flat[k].as_ref().unwrap().0)).max().unwrap_or(0);
                let fits = (i..j).all(|k| {
                    let (head, rest, _) = flat[k].as_ref().unwrap();
                    let alone = indent + width(head) + 1 + width(rest) + 1;
                    alone > self.width || indent + most + 1 + width(rest) + 1 <= self.width
                });
                // (patterns of a match are put in a column only when they are short)
                if fits && (!*arrow || most <= 24) {
                    for k in i..j {
                        pads[k] = most - width(&flat[k].as_ref().unwrap().0);
                    }
                }
            }
            i = j;
        }
        for (k, m) in seq.members.iter().enumerate() {
            if m.nodes.is_empty() {
                continue;
            }
            self.newline(indent);
            if m.blank {
                if top {
                    self.blank();
                } else {
                    self.lines.push(Line { blank: true, ..Line::default() });
                }
            }
            for (b, c) in &m.lead {
                if *b {
                    self.lines.push(Line { blank: true, ..Line::default() });
                }
                if !c.is_empty() {
                    self.comment_line(indent, c);
                }
            }
            let end = if top { if m.ended { ";" } else { "" } } else if commas || k + 1 < seq.members.len() { "," } else { "" };
            match &flat[k] {
                Some((head, rest, arrow)) if pads[k] > 0 || self.col() + width(head) + 1 + width(rest) + end.len() <= self.width => {
                    let pad = " ".repeat(pads[k]);
                    if *arrow {
                        self.text(&format!("{head}{pad} {rest}"));
                    } else {
                        self.text(&format!("{head}{pad} {rest}"));
                    }
                }
                _ => self.seq(&m.nodes, indent, end.len()),
            }
            self.text(end);
            if let Some(c) = &m.trail {
                self.cur.comment = Some(c.clone());
            }
        }
        for (b, c) in &seq.dangling {
            self.newline(indent);
            if *b {
                self.lines.push(Line { blank: true, ..Line::default() });
            }
            self.comment_line(indent, c);
        }
    }

    /// A member's nodes from the current column, `tail` characters following them.
    fn seq(&mut self, nodes: &[Node], indent: usize, tail: usize) {
        if let Some(f) = flat_nodes(nodes) {
            if self.col() + width(&f) + tail <= self.width {
                self.text(&f);
                return;
            }
        }
        let last = nodes.iter().rposition(|n| matches!(n, Node::Group(_)));
        // a choice too long for its line (`A | B | …`) goes on at each `|` that would pass
        // the line's end, one level in
        let bar = |n: &Node| matches!(n, Node::Atom(t) if t.text == "|" && t.k == K::Atom);
        let bars = nodes.iter().any(bar);
        for (i, n) in nodes.iter().enumerate() {
            if bars && bar(n) && !self.cur.code.trim().is_empty() {
                let next = nodes[i + 1..].iter().position(bar).map_or(nodes.len(), |k| i + 1 + k);
                let rest = flat_nodes(&nodes[i..next]).map_or(0, |s| width(&s)) + if next == nodes.len() { tail } else { 0 };
                if self.col() + 1 + rest > self.width {
                    self.newline(indent + 4);
                    self.text("| ");
                    continue;
                }
            }
            if i > 0 && !self.cur.code.is_empty() && self.cur.comment.is_none() && !self.cur.code.ends_with("| ") {
                let g = gap(&nodes[i - 1], n);
                self.text(g);
            }
            match n {
                Node::Atom(t) => self.text(&t.text),
                Node::Comment(c) => {
                    // drop the space put before it
                    let t = self.cur.code.trim_end().len();
                    self.cur.code.truncate(t);
                    self.cur.comment = Some(c.clone());
                    self.newline(indent + 4);
                }
                Node::Group(g) => {
                    // what follows it on its line: the rest (the last bracket), or the words
                    // up to the next bracket and that bracket's opening
                    let after = if Some(i) == last {
                        flat_nodes(&nodes[i + 1..]).map_or(0, |s| width(&s)) + tail
                    } else {
                        let next = nodes[i + 1..].iter().position(|n| matches!(n, Node::Group(_))).map_or(nodes.len(), |k| i + 1 + k);
                        flat_nodes(&nodes[i + 1..next]).map_or(0, |s| width(&s)) + 2
                    };
                    // (a key in brackets straight after a name, `fields[k: Str]`, is one
                    // pattern: no `,` after it, which the key does not take)
                    let key = g.open == '['
                        && g.seq.members.iter().filter(|m| !m.nodes.is_empty()).count() == 1
                        && i > 0
                        && matches!(&nodes[i - 1], Node::Atom(t) if t.text.ends_with(|c: char| c.is_alphanumeric() || c == '_')
                            && !matches!(t.text.as_str(), "in" | "match" | "is" | "for" | "and" | "or" | "not"));
                    match flat_group(g) {
                        Some(f) if self.col() + width(&f) + after <= self.width => self.text(&f),
                        _ => self.group_with(g, indent, after, !key),
                    }
                }
            }
        }
    }

    /// A bracket that does not fit, opened at the end of the current line, its members each
    /// with a `,` after them when `commas` (and not in parentheses).
    fn group_with(&mut self, g: &Group, indent: usize, after: usize, commas: bool) {
        let ms: Vec<&Member> = g.seq.members.iter().filter(|m| !m.nodes.is_empty()).collect();
        let plain = g.open_comment.is_none() && g.seq.dangling.is_empty();
        if plain && ms.len() == 1 && ms[0].lead.is_empty() && ms[0].trail.is_none() {
            let nodes = &ms[0].nodes;
            let walk = nodes.iter().position(|n| matches!(n, Node::Atom(t) if t.text == "for"));
            let ends_in_group = nodes.iter().any(|n| matches!(n, Node::Group(_)));
            if let (Some(w), true) = (walk, w_ok(nodes)) {
                // a walk: what it writes, then its `for` parts, on one line when they fit and
                // else each `for` (a walk inside a walk) on a line of its own
                self.text(&g.open.to_string());
                self.newline(indent + 4);
                self.seq(&nodes[..w], indent + 4, 0);
                let fits = flat_nodes(&nodes[w..]).is_some_and(|f| indent + 4 + width(&f) <= self.width);
                let fors: Vec<usize> = if fits {
                    vec![w]
                } else {
                    (w..nodes.len()).filter(|&i| matches!(&nodes[i], Node::Atom(t) if t.text == "for")).collect()
                };
                for (k, &start) in fors.iter().enumerate() {
                    let end = fors.get(k + 1).copied().unwrap_or(nodes.len());
                    self.newline(indent + 4);
                    self.seq(&nodes[start..end], indent + 4, 0);
                }
                self.newline(indent);
                self.text(&g.close.to_string());
                return;
            }
            if ends_in_group && walk.is_none() {
                // its one member's last bracket is opened instead
                let brace = g.open == '{';
                self.text(&format!("{}{}", g.open, if brace { " " } else { "" }));
                self.seq(nodes, indent, after + 1 + usize::from(brace));
                self.text(&format!("{}{}", if brace { " " } else { "" }, g.close));
                return;
            }
        }
        self.text(&g.open.to_string());
        if let Some(c) = &g.open_comment {
            self.cur.comment = Some(c.clone());
        }
        self.members_with(&g.seq, indent + 4, false, commas && g.open != '(');
        self.newline(indent);
        self.text(&g.close.to_string());
    }

    fn finish(mut self) -> String {
        self.newline(0);
        while self.lines.last().is_some_and(|l| l.blank || (l.code.is_empty() && l.comment.is_none())) {
            self.lines.pop();
        }
        // the comments at the ends of lines one under the other, in one column
        let n = self.lines.len();
        let mut at = vec![0usize; n];
        let end = |l: &Line| l.indent + width(&l.code);
        let mut i = 0;
        while i < n {
            if self.lines[i].comment.is_none() || self.lines[i].code.is_empty() {
                i += 1;
                continue;
            }
            let mut j = i + 1;
            while j < n
                && self.lines[j].comment.is_some()
                && !self.lines[j].code.is_empty()
                && self.lines[j].indent == self.lines[i].indent
            {
                j += 1;
            }
            let col = (i..j).map(|k| end(&self.lines[k])).max().unwrap_or(0) + 2;
            let fits = (i..j).all(|k| col + width(self.lines[k].comment.as_deref().unwrap_or("")) <= self.width);
            for k in i..j {
                at[k] = if fits { col } else { end(&self.lines[k]) + 2 };
            }
            i = j;
        }
        // a comment that would take its line past the width goes on a line of its own above
        // it (not a doc comment, which is about what follows it)
        let mut lines: Vec<Line> = Vec::new();
        let mut moved = vec![];
        for (k, l) in self.lines.iter().enumerate() {
            let c = l.comment.as_deref().unwrap_or("");
            let over = l.comment.is_some() && !l.code.is_empty() && at[k].max(end(l) + 2) + width(c) > self.width && end(l) <= self.width;
            if over && !c.starts_with("///") && !c.starts_with("//!") {
                lines.push(Line { indent: l.indent, code: c.to_string(), ..Line::default() });
                moved.push(0);
                lines.push(Line { comment: None, ..l.clone() });
            } else {
                lines.push(l.clone());
            }
            moved.push(at[k]);
        }
        let at = moved;
        self.lines = lines;
        let mut s = String::new();
        for (k, l) in self.lines.iter().enumerate() {
            if !l.blank {
                s.push_str(&" ".repeat(l.indent));
                s.push_str(&l.code);
                if let Some(c) = &l.comment {
                    if l.code.is_empty() {
                        s.push_str(c);
                    } else {
                        let pad = at[k].saturating_sub(end(l)).max(1);
                        s.push_str(&" ".repeat(pad));
                        s.push_str(c);
                    }
                }
            }
            let t = s.trim_end_matches(' ').len();
            s.truncate(t);
            s.push('\n');
        }
        s
    }
}

/// Whether a walk's `for` stands after what it writes (not first).
fn w_ok(nodes: &[Node]) -> bool {
    nodes.iter().position(|n| matches!(n, Node::Atom(t) if t.text == "for")).is_some_and(|w| w > 0)
}

// ---------------------------------------------------------------- meaning

/// Whether two texts are the same program: the same tokens (a comma before a closing
/// bracket aside, and doc comments compared without the spaces at their ends), the same
/// syntax tree, and the same comments in the same order. `Err` says what differs.
pub fn same_meaning(a: &str, b: &str) -> Result<(), String> {
    let toks = |s: &str| -> Result<String, String> {
        let ts: proc_macro2::TokenStream = s.parse().map_err(|e| format!("not Rust tokens: {e}"))?;
        let mut out = String::new();
        flat_tokens(ts, &mut out);
        Ok(out)
    };
    let (ta, tb) = (toks(a)?, toks(b)?);
    if ta != tb {
        let at = ta.chars().zip(tb.chars()).take_while(|(x, y)| x == y).count();
        let near = |t: &str| t.chars().skip(at.saturating_sub(40)).take(80).collect::<String>();
        return Err(format!("the tokens differ near\n  {}\n  {}", near(&ta), near(&tb)));
    }
    let tree = |s: &str| crate::book::parse_program_str(s).map(|p| {
        let docs: Vec<Option<String>> = p
            .items
            .iter()
            .map(|i| match i {
                crate::book::Item::Statement(s) => s.doc.clone(),
                _ => None,
            })
            .collect();
        format!("{p}\n{:?}\n{docs:?}", p.doc)
    });
    match (tree(a), tree(b)) {
        (Ok(x), Ok(y)) if x != y => return Err("the syntax trees differ".into()),
        (Ok(_), Err(e)) => return Err(format!("the laid out text does not parse: {}", e.message)),
        _ => {}
    }
    let comments = |s: &str| -> Vec<String> {
        lex(s).unwrap_or_default().into_iter().filter(|t| t.k == K::Comment).map(|t| t.text).collect()
    };
    if comments(a) != comments(b) {
        return Err("the comments differ".into());
    }
    Ok(())
}

fn flat_tokens(ts: proc_macro2::TokenStream, out: &mut String) {
    use proc_macro2::{Delimiter, TokenTree};
    let tts: Vec<TokenTree> = ts.into_iter().collect();
    for (i, t) in tts.iter().enumerate() {
        match t {
            TokenTree::Group(g) => {
                let (o, c) = match g.delimiter() {
                    Delimiter::Brace => ("{", "}"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::None => ("", ""),
                };
                // a doc comment, its text without spaces at the ends of its lines
                let inner = g.stream().to_string();
                if g.delimiter() == Delimiter::Bracket && inner.starts_with("doc =") {
                    let lit: String = inner.trim_start_matches("doc =").trim().to_string();
                    out.push_str(&format!("#[doc {}]", lit.replace("\\n", "\n").lines().map(str::trim_end).collect::<Vec<_>>().join("\n")));
                    continue;
                }
                out.push_str(o);
                flat_tokens(g.stream(), out);
                out.push_str(c);
            }
            TokenTree::Punct(p) => {
                // a comma before a closing bracket is the same as none
                if p.as_char() == ',' && i + 1 == tts.len() {
                    continue;
                }
                out.push(p.as_char());
                out.push(if p.spacing() == proc_macro2::Spacing::Joint { '~' } else { ' ' });
            }
            other => {
                out.push_str(&other.to_string());
                out.push(' ');
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(src: &str, want: &str) {
        let got = format(src);
        assert_eq!(got, want, "\n--- got\n{got}--- want\n{want}");
        assert_eq!(format(&got), got, "laid out twice differs");
        same_meaning(src, &got).unwrap();
    }

    #[test]
    fn a_struct_that_does_not_fit_has_a_field_a_line() {
        check(
            "/// The top of the page: who is signed in.\n\
             banner: Component: { show_user: UserProfile, current: Str,\n    \
             view: header: { body: [\"Signed in as \", show_user: { user_id: current }] } };  // the banner\n",
            "/// The top of the page: who is signed in.\n\
             banner: Component: {\n    \
             show_user: UserProfile,\n    \
             current:   Str,\n    \
             view:      header: { body: [\"Signed in as \", show_user: { user_id: current }] },\n\
             };  // the banner\n",
        );
    }

    #[test]
    fn what_fits_stays_on_its_line() {
        check("room:  {w:3,h: 4 ,area: w*h};\n", "room: { w: 3, h: 4, area: w*h };\n");
        check("xs: [ 1, 2, 3, ];\nys: xs[0];\n", "xs: [1, 2, 3];\nys: xs[0];\n");
    }

    #[test]
    fn a_quoted_name_is_in_the_column_too() {
        check(
            "row: {\n    \"data-row\": 4,\n    title: \"Home\",\n    for: \"q\",\n};\n",
            "row: { \"data-row\": 4, title: \"Home\", for: \"q\" };\n",
        );
        check(
            "\"data-row\": 4;\ntitle: \"Home\";\n",
            "\"data-row\": 4;\ntitle:      \"Home\";\n",
        );
    }

    #[test]
    fn statements_one_under_the_other_are_in_a_column() {
        check(
            "answer: 42;\ngreeting: \"hello\"; // a text\nratio: 1 / 3; // exact\n\nother: 1;\n",
            "answer:   42;\ngreeting: \"hello\";  // a text\nratio:    1 / 3;    // exact\n\nother: 1;\n",
        );
    }

    #[test]
    fn one_member_that_ends_in_a_bracket_closes_with_it() {
        let src = "written: (join: { parts: [(html_part: { part: one, at: place }).html for one in many], by: \", \" }).text;\n";
        check(
            src,
            "written: (join: {\n    parts: [(html_part: { part: one, at: place }).html for one in many],\n    by:    \", \",\n}).text;\n",
        );
    }

    #[test]
    fn match_arms_are_in_a_column() {
        check(
            "sign: { n: Int32, word: match n { 0 => \"zero\", > 0 => \"positive\", _ => \"negative\" }, twice: n * 2 };\n",
            "sign: {\n    n: Int32,\n    word: match n {\n        0   => \"zero\",\n        > 0 => \"positive\",\n        _   => \"negative\",\n    },\n    twice: n * 2,\n};\n",
        );
        // two short arms stay on one line
        check("shown: match user { Missing => user_id, name => name };\n", "shown: match user { Missing => user_id, name => name };\n");
    }

    #[test]
    fn a_long_choice_goes_on_at_a_bar() {
        check(
            "Message: NewTodo | Toggle | ToggleAll | StartEdit | SaveEdit | EditKey | Destroy | ShowOnly | ClearCompleted | SwitchTheme;\n",
            "Message: NewTodo | Toggle | ToggleAll | StartEdit | SaveEdit | EditKey | Destroy\n    | ShowOnly | ClearCompleted | SwitchTheme;\n",
        );
    }

    #[test]
    fn parentheses_opened_have_no_comma_at_their_end() {
        check(
            "extern parse_a_long_name: fn (FirstArgumentType, SecondArgumentType, ThirdArgumentType) => Str;\n",
            "extern parse_a_long_name: fn (\n    FirstArgumentType,\n    SecondArgumentType,\n    ThirdArgumentType\n) => Str;\n",
        );
    }

    #[test]
    fn comments_and_empty_lines_are_kept() {
        let src = "//! prose\n//!\n//! more\n\npage: {\n    // the database\n    profile: P: { db: users },\n\n    // the parts\n    top: banner: { show_user: profile, current: selected }, // top\n    side: sidebar: { show_user: profile, current: selected },\n};\n";
        check(
            src,
            "//! prose\n//!\n//! more\n\npage: {\n    // the database\n    profile: P: { db: users },\n\n    // the parts\n    top:  banner: { show_user: profile, current: selected },  // top\n    side: sidebar: { show_user: profile, current: selected },\n};\n",
        );
    }

    #[test]
    fn texts_are_left_as_they_are() {
        check("a: f\"<p>{x}, {y}</p>\";\nb: r#\"a\"b\"#;\nc: f\"{n:>4}\";\n", "a: f\"<p>{x}, {y}</p>\";\nb: r#\"a\"b\"#;\nc: f\"{n:>4}\";\n");
    }

    #[test]
    fn unclosed_brackets_are_given_back() {
        assert_eq!(format("a: { b: 1"), "a: { b: 1");
    }
}
