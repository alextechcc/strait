//! Writing the tree back as text, with every operator group in parentheses so that the
//! grouping the parser chose can be seen (used by tests and in messages).

use super::ast::*;
use std::fmt::{self, Display, Formatter, Write};

fn num(r: &num_rational::BigRational) -> String {
    use num_traits::{One, Zero};
    if r.denom().is_one() {
        return r.numer().to_string();
    }
    // a decimal when the denominator is made of 2s and 5s, else a fraction
    let mut d = r.denom().clone();
    let (two, five) = (num_bigint::BigInt::from(2), num_bigint::BigInt::from(5));
    let mut places = 0usize;
    let mut twos = 0usize;
    let mut fives = 0usize;
    while (&d % &two).is_zero() {
        d /= &two;
        twos += 1;
    }
    while (&d % &five).is_zero() {
        d /= &five;
        fives += 1;
    }
    if !d.is_one() {
        return format!("({} / {})", r.numer(), r.denom());
    }
    places += twos.max(fives);
    let scaled = r * num_rational::BigRational::from_integer(num_traits::pow(
        num_bigint::BigInt::from(10),
        places,
    ));
    let n = scaled.to_integer();
    let neg = n < num_bigint::BigInt::zero();
    let digits = if neg { (-n).to_string() } else { n.to_string() };
    let digits = format!("{:0>width$}", digits, width = places + 1);
    let (i, f) = digits.split_at(digits.len() - places);
    format!("{}{}.{}", if neg { "-" } else { "" }, i, f)
}

impl Display for Expr {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match &self.kind {
            ExprKind::Number(r) => f.write_str(&num(r)),
            ExprKind::Text(s) => write!(f, "{s:?}"),
            ExprKind::Bool(b) => write!(f, "{b}"),
            ExprKind::Name(n) => f.write_str(&n.name),
            ExprKind::Outer { name, up } => {
                for _ in 0..*up {
                    f.write_char('^')?;
                }
                f.write_str(&name.name)
            }
            ExprKind::Any => f.write_str("_"),
            ExprKind::Never => f.write_str("never"),
            ExprKind::Here => f.write_str("here"),
            ExprKind::FieldName(n) => write!(f, ".{}", n.name),
            ExprKind::Field { base, name } => write!(f, "{base}.{}", name.name),
            ExprKind::Index { base, index } => write!(f, "{base}[{index}]"),
            ExprKind::Slice { base, from, to } => {
                write!(f, "{base}[")?;
                if let Some(a) = from {
                    write!(f, "{a}")?;
                }
                f.write_str("..")?;
                if let Some(b) = to {
                    write!(f, "{b}")?;
                }
                f.write_str("]")
            }
            ExprKind::Range { from, to } => match to {
                Some(t) => write!(f, "({from}..{t})"),
                None => write!(f, "({from}..)"),
            },
            ExprKind::Neg(e) => write!(f, "(-{e})"),
            ExprKind::Not(e) => write!(f, "(not {e})"),
            ExprKind::Bound { op, value, .. } => write!(f, "({} {value})", op.text()),
            ExprKind::In(e) => write!(f, "(in {e})"),
            ExprKind::Section(e) => write!(f, "{e}"),
            ExprKind::Subject => Ok(()),
            ExprKind::Regex(r) => {
                // as many `#` as it takes for the text not to close the literal
                let mut h = String::new();
                while r.contains(&format!("\"{h}")) {
                    h.push('#');
                }
                write!(f, "r{h}\"{r}\"{h}")
            }
            ExprKind::Is { value, pattern } => write!(f, "({value} is {pattern})"),
            ExprKind::Binary {
                op: BinOp::Both,
                left,
                right,
                ..
            } => write!(f, "({left}: {right})"),
            ExprKind::Binary {
                op, left, right, ..
            } => write!(f, "({left} {} {right})", op.text()),
            ExprKind::List { items, rest } => {
                let mut parts: Vec<String> = items.iter().map(|e| e.to_string()).collect();
                if let Some(r) = rest {
                    parts.push(format!("..{r}"));
                }
                write!(f, "[{}]", parts.join(", "))
            }
            ExprKind::Struct { entries } => {
                let parts: Vec<String> = entries
                    .iter()
                    .map(|e| match e {
                        Entry::Statement(s) => s.to_string(),
                        Entry::Copy { from, .. } => format!("..{from}"),
                    })
                    .collect();
                if parts.is_empty() {
                    f.write_str("{}")
                } else {
                    write!(f, "{{ {} }}", parts.join(", "))
                }
            }
            ExprKind::Concat { parts, .. } => {
                let ps: Vec<String> = parts
                    .iter()
                    .map(|p| match p {
                        Part::One(e) => e.to_string(),
                        Part::Spread(e) => format!("..{e}"),
                    })
                    .collect();
                write!(f, "[{}]", ps.join(", "))
            }
            ExprKind::Repeat { group, count } => {
                let g = group.to_string();
                let inner = g.strip_prefix('[').and_then(|x| x.strip_suffix(']')).unwrap_or(&g);
                write!(f, "[{inner}; {count}]")
            }
            ExprKind::ListFor(x) => write!(f, "[{x}]"),
            ExprKind::StructFor(x) => write!(f, "{{ {x} }}"),
            ExprKind::Match { subject, arms } => {
                write!(f, "match {subject} {{ ")?;
                for (i, a) in arms.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{} => {}", a.pattern, a.result)?;
                }
                f.write_str(" }")
            }
        }
    }
}

impl Display for For {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        // in braces the body is the field written, `k: v`, kept as the pair `[k, v]`
        match (&self.body.kind, self.fields) {
            (ExprKind::List { items, rest: None }, true) if items.len() == 2 => {
                write!(f, "{}: {} for ", items[0], items[1])?
            }
            _ => write!(f, "{} for ", self.body)?,
        }
        for (i, c) in self.clauses.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            match c.field_patterns() {
                Some((k, v)) => write!(f, "{k}: {v} in {}", c.list)?,
                None => write!(f, "{} in {}", c.pattern, c.list)?,
            }
        }
        Ok(())
    }
}

impl Display for Pattern {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match &self.kind {
            PatternKind::Name(n) => f.write_str(&n.name),
            PatternKind::Any => f.write_str("_"),
            PatternKind::Within { pattern, set } => write!(f, "({pattern}: {set})"),
            PatternKind::List { items, rest } => {
                let mut parts: Vec<String> = items.iter().map(|p| p.to_string()).collect();
                if let Some(r) = rest {
                    parts.push(format!("..{r}"));
                }
                write!(f, "[{}]", parts.join(", "))
            }
            PatternKind::Seq { parts } => {
                let ps: Vec<String> = parts
                    .iter()
                    .map(|p| match p {
                        Part::One(e) => e.to_string(),
                        Part::Spread(e) => format!("..{e}"),
                    })
                    .collect();
                write!(f, "[{}]", ps.join(", "))
            }
            PatternKind::Struct { fields } => {
                if fields.is_empty() {
                    return f.write_str("{}");
                }
                let parts: Vec<String> = fields
                    .iter()
                    .map(|x| format!("{}: {}", x.field.name, x.pattern))
                    .collect();
                write!(f, "{{ {} }}", parts.join(", "))
            }
            PatternKind::Test(e) => write!(f, "{e}"),
        }
    }
}

impl Display for Left {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Left::Pattern(p) => write!(f, "{p}"),
            Left::Condition(e) => write!(f, "{e}"),
        }
    }
}

impl Display for Statement {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.left, self.right)
    }
}

impl Display for Item {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Item::Statement(s) => write!(f, "{s};"),
            Item::Tag(t) => write!(f, "tag {};", t.name.name),
            Item::Include(i) => {
                write!(f, "include {:?}", i.file)?;
                if let Some(n) = &i.as_name {
                    write!(f, " as {}", n.name)?;
                }
                f.write_char(';')
            }
            Item::ExternType(e) => {
                write!(f, "extern {}", e.name.name)?;
                if let Some(p) = &e.path {
                    write!(f, " = {}", p.text)?;
                }
                f.write_char(';')
            }
            Item::Scope(s) => {
                for it in &s.items {
                    writeln!(f, "{it}")?;
                }
                Ok(())
            }
            Item::Export(e) => {
                write!(f, "export {}", e.name.name)?;
                if let Some(p) = &e.path {
                    write!(f, " = {}", p.text)?;
                }
                f.write_char(';')
            }
            Item::ExternRustFn(e) => {
                let ins: Vec<String> = e.inputs.iter().map(|x| x.to_string()).collect();
                write!(
                    f,
                    "extern {}: fn ({}) => {}",
                    e.name.name,
                    ins.join(", "),
                    e.output
                )?;
                if let Some(p) = &e.path {
                    write!(f, " = {}", p.text)?;
                }
                f.write_char(';')
            }
        }
    }
}

impl Display for Program {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for i in &self.items {
            writeln!(f, "{i}")?;
        }
        Ok(())
    }
}
