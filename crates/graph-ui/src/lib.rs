//! `Interface`: a Rust type says what its editor is ([`Ui`]) and reads and writes its values
//! as JSON. The notebook's Inputs pane is one renderer over `Ui`; a runner's inputs, its
//! output and its state all go through this trait.
//!
//! ```
//! use graph_ui::{Interface, Json};
//!
//! #[derive(Interface, Debug, PartialEq)]
//! enum Shape { Dot, Circle(f64), Rect { w: u8, h: u8 } }
//!
//! let v = Shape::from_json(&Json::parse(r#"{"Rect":{"w":3,"h":4}}"#).unwrap()).unwrap();
//! assert_eq!(v, Shape::Rect { w: 3, h: 4 });
//! assert_eq!(Shape::Dot.to_json().to_string(), r#""Dot""#);
//! let e = Shape::from_json(&Json::parse(r#"{"Rect":{"w":300,"h":4}}"#).unwrap()).unwrap_err();
//! assert_eq!(e.to_string(), "Rect.w: 300 is not a u8 (0 ..= 255)");
//! ```

// the derive names this crate as `::graph_ui`, here too
extern crate self as graph_ui;

mod json;
mod runner;
mod ui;

pub use graph_ui_derive::{runner, Interface};
pub use json::Json;
pub use runner::{answer, ran_json, serve, serve_main, Ran, Runner};
pub use ui::Ui;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::hash::Hash;

/// Why a JSON value is not a value of the type: where in it (`items[2].qty`), and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    pub path: String,
    pub why: String,
}

impl Error {
    pub fn new(why: impl Into<String>) -> Error {
        Error { path: String::new(), why: why.into() }
    }
    /// The same error, inside the field `name`.
    pub fn in_field(mut self, name: &str) -> Error {
        self.path = match self.path.as_str() {
            "" => name.to_string(),
            p if p.starts_with('[') => format!("{name}{p}"),
            p => format!("{name}.{p}"),
        };
        self
    }
    /// The same error, inside member `k`.
    pub fn in_item(mut self, k: usize) -> Error {
        self.path = match self.path.as_str() {
            "" => format!("[{k}]"),
            p if p.starts_with('[') => format!("[{k}]{p}"),
            p => format!("[{k}].{p}"),
        };
        self
    }
    fn expected(what: &str, got: &Json) -> Error {
        Error::new(format!("expected {what}, got {}", got.kind()))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            f.write_str(&self.why)
        } else {
            write!(f, "{}: {}", self.path, self.why)
        }
    }
}

impl std::error::Error for Error {}

thread_local! {
    /// The named types whose editor is being worked out, outermost first.
    static DESCRIBING: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The editor of a named type (what the derive writes `interface()` with). A type met
/// again inside its own editor is a [`Ui::Ref`] to it, so that a type that holds itself
/// has an editor that ends. `key` tells types of one name apart (its module's path).
pub fn named(key: &'static str, name: &str, ui: impl FnOnce() -> Ui) -> Ui {
    if DESCRIBING.with(|d| d.borrow().contains(&key)) {
        return Ui::Ref(name.to_string());
    }
    DESCRIBING.with(|d| d.borrow_mut().push(key));
    let out = ui();
    DESCRIBING.with(|d| d.borrow_mut().pop());
    out
}

/// Where an input starts when it is not given: its type's `Default`, when it has one.
/// (`(&&Start::<T>::new()).start()` is `Some` exactly when `T: Default`: the method of the
/// reference is found first.)
pub mod start {
    use super::{Interface, Json};
    pub struct Start<T>(std::marker::PhantomData<T>);
    impl<T> Start<T> {
        #[allow(clippy::new_without_default)]
        pub fn new() -> Self {
            Start(std::marker::PhantomData)
        }
    }
    pub trait ViaDefault {
        fn start(&self) -> Option<Json>;
    }
    impl<T: Default + Interface> ViaDefault for &Start<T> {
        fn start(&self) -> Option<Json> {
            Some(T::default().to_json())
        }
    }
    pub trait ViaNothing {
        fn start(&self) -> Option<Json>;
    }
    impl<T> ViaNothing for Start<T> {
        fn start(&self) -> Option<Json> {
            None
        }
    }
}

/// A type the Inputs pane can edit: its editor, and its values as JSON (in the form [`Ui`]
/// gives for each kind). `from_json` is the door: it takes only values of the type.
pub trait Interface: Sized {
    fn interface() -> Ui;
    fn to_json(&self) -> Json;
    fn from_json(v: &Json) -> Result<Self, Error>;
}

impl Interface for () {
    fn interface() -> Ui {
        Ui::Unit
    }
    fn to_json(&self) -> Json {
        Json::Null
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        match v {
            Json::Null => Ok(()),
            other => Err(Error::expected("null", other)),
        }
    }
}

impl Interface for bool {
    fn interface() -> Ui {
        Ui::Bool
    }
    fn to_json(&self) -> Json {
        Json::Bool(*self)
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        match v {
            Json::Bool(b) => Ok(*b),
            other => Err(Error::expected("true or false", other)),
        }
    }
}

/// The digits of a whole number given as a JSON number or as a text.
fn whole_digits(v: &Json) -> Result<&str, Error> {
    let t = match v {
        Json::Num(t) | Json::Str(t) => t.trim(),
        other => return Err(Error::expected("a whole number", other)),
    };
    let body = t.strip_prefix('-').unwrap_or(t);
    if body.is_empty() || !body.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error::new(format!("{t} is not a whole number")));
    }
    Ok(t)
}

macro_rules! ints {
    ($($t:ident)*) => {$(
        impl Interface for $t {
            fn interface() -> Ui {
                Ui::int(stringify!($t), $t::MIN, $t::MAX)
            }
            /// A number a browser keeps exactly (below 2^53) is a JSON number; a larger one
            /// is its digits as a text.
            fn to_json(&self) -> Json {
                let digits = self.to_string();
                // fewer than 16 digits: below 10^15, so below 2^53
                let safe = digits.trim_start_matches('-').len() < 16;
                if safe { Json::num(self) } else { Json::Str(self.to_string()) }
            }
            fn from_json(v: &Json) -> Result<Self, Error> {
                let t = whole_digits(v)?;
                t.parse::<$t>().map_err(|_| {
                    Error::new(format!("{t} is not a {} ({} ..= {})", stringify!($t), $t::MIN, $t::MAX))
                })
            }
        }
    )*};
}
ints!(i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);

macro_rules! floats {
    ($($t:ident)*) => {$(
        impl Interface for $t {
            fn interface() -> Ui {
                Ui::Float { ty: stringify!($t).into() }
            }
            /// What is no number of JSON is a text: `"NaN"`, `"inf"`, `"-inf"`.
            fn to_json(&self) -> Json {
                if self.is_nan() {
                    Json::str("NaN")
                } else if self.is_infinite() {
                    Json::str(if *self > 0.0 { "inf" } else { "-inf" })
                } else {
                    Json::num(self)
                }
            }
            /// A number too large for the type is refused, not rounded to infinity:
            /// infinity is given by name.
            fn from_json(v: &Json) -> Result<Self, Error> {
                match v {
                    Json::Str(s) => match s.trim() {
                        "NaN" | "nan" => Ok($t::NAN),
                        "inf" | "+inf" | "Infinity" | "infinity" => Ok($t::INFINITY),
                        "-inf" | "-Infinity" | "-infinity" => Ok($t::NEG_INFINITY),
                        other => Err(Error::new(format!("\"{other}\" is not a number, NaN, inf or -inf"))),
                    },
                    Json::Num(t) => match t.parse::<$t>() {
                        Ok(x) if x.is_finite() => Ok(x),
                        _ => Err(Error::new(format!("{t} is too large for an {} (give inf by name)", stringify!($t)))),
                    },
                    other => Err(Error::expected("a number", other)),
                }
            }
        }
    )*};
}
floats!(f32 f64);

impl Interface for char {
    fn interface() -> Ui {
        Ui::Char
    }
    fn to_json(&self) -> Json {
        Json::Str(self.to_string())
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        let Json::Str(s) = v else { return Err(Error::expected("one character", v)) };
        let mut cs = s.chars();
        match (cs.next(), cs.next()) {
            (Some(c), None) => Ok(c),
            _ => Err(Error::new(format!("{s:?} is {} characters, not one", s.chars().count()))),
        }
    }
}

impl Interface for String {
    fn interface() -> Ui {
        Ui::Str { pattern: None }
    }
    fn to_json(&self) -> Json {
        Json::Str(self.clone())
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        match v {
            Json::Str(s) => Ok(s.clone()),
            other => Err(Error::expected("a text", other)),
        }
    }
}

/// A text known when compiling (an output the program works out when it is compiled, kept
/// as a constant): shown as any text, never given, since a text that arrives is not `'static`.
impl Interface for &'static str {
    fn interface() -> Ui {
        String::interface()
    }
    fn to_json(&self) -> Json {
        Json::Str((*self).to_string())
    }
    fn from_json(_: &Json) -> Result<Self, Error> {
        Err(Error::new("a text known when compiling is not given".to_string()))
    }
}

impl Interface for Box<str> {
    fn interface() -> Ui {
        String::interface()
    }
    fn to_json(&self) -> Json {
        Json::Str(self.to_string())
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        String::from_json(v).map(String::into_boxed_str)
    }
}

/// A text that is borrowed when the program knows it and owned when it was worked out
/// (what generated code keeps a text output as): a text like any other.
impl Interface for std::borrow::Cow<'static, str> {
    fn interface() -> Ui {
        String::interface()
    }
    fn to_json(&self) -> Json {
        Json::Str(self.to_string())
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        String::from_json(v).map(std::borrow::Cow::Owned)
    }
}

impl<T: Interface> Interface for Box<T> {
    fn interface() -> Ui {
        T::interface()
    }
    fn to_json(&self) -> Json {
        (**self).to_json()
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        T::from_json(v).map(Box::new)
    }
}

impl<T: Interface> Interface for Option<T> {
    fn interface() -> Ui {
        Ui::Option(Box::new(T::interface()))
    }
    fn to_json(&self) -> Json {
        match self {
            None => Json::Null,
            Some(x) => Json::obj([("some", x.to_json())]),
        }
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        match v {
            Json::Null => Ok(None),
            Json::Obj(fs) if fs.len() == 1 && fs[0].0 == "some" => T::from_json(&fs[0].1).map(Some),
            other => Err(Error::expected("null or {\"some\": value}", other)),
        }
    }
}

/// A value written in the language, as text: for an input whose set has no Rust type
/// here. The page shows it as a box to write the value in. JSON: the text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Written(pub String);

impl Interface for Written {
    fn interface() -> Ui {
        Ui::Expr { set: String::new() }
    }
    fn to_json(&self) -> Json {
        Json::Str(self.0.clone())
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        String::from_json(v).map(Written)
    }
}

/// JSON: `{"Ok": value}` or `{"Err": error}`.
impl<T: Interface, E: Interface> Interface for Result<T, E> {
    fn interface() -> Ui {
        Ui::Enum {
            name: "Result".into(),
            variants: vec![("Ok".into(), T::interface()), ("Err".into(), E::interface())],
        }
    }
    fn to_json(&self) -> Json {
        match self {
            Ok(x) => Json::obj([("Ok", x.to_json())]),
            Err(e) => Json::obj([("Err", e.to_json())]),
        }
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        match v {
            Json::Obj(fs) if fs.len() == 1 && fs[0].0 == "Ok" => Ok(Ok(T::from_json(&fs[0].1).map_err(|e| e.in_field("Ok"))?)),
            Json::Obj(fs) if fs.len() == 1 && fs[0].0 == "Err" => Ok(Err(E::from_json(&fs[0].1).map_err(|e| e.in_field("Err"))?)),
            other => Err(Error::expected("{\"Ok\": value} or {\"Err\": error}", other)),
        }
    }
}

/// The list store of generated code: a list.
#[cfg(feature = "stores")]
impl<T: Interface> Interface for graph_std::VecList<T> {
    fn interface() -> Ui {
        Ui::list(T::interface())
    }
    fn to_json(&self) -> Json {
        Json::Arr(self.iter().map(T::to_json).collect())
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        each(v).map(graph_std::VecList::from_vec)
    }
}

/// The pool store of generated code: a list of at most `N` members.
#[cfg(feature = "stores")]
impl<T: Interface, const N: usize> Interface for graph_std::PoolVec<T, N> {
    fn interface() -> Ui {
        Ui::List { item: Box::new(T::interface()), min: None, max: Some(N as u64) }
    }
    fn to_json(&self) -> Json {
        Json::Arr(self.as_slice().iter().map(T::to_json).collect())
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        let xs: Vec<T> = each(v)?;
        let n = xs.len();
        let mut out = graph_std::PoolVec::new();
        for x in xs {
            if out.try_push(x).is_err() {
                return Err(Error::new(format!("{n} members, more than {N}")));
            }
        }
        Ok(out)
    }
}

fn items(v: &Json) -> Result<&[Json], Error> {
    match v {
        Json::Arr(xs) => Ok(xs),
        other => Err(Error::expected("a list", other)),
    }
}

fn each<T: Interface>(v: &Json) -> Result<Vec<T>, Error> {
    items(v)?.iter().enumerate().map(|(k, x)| T::from_json(x).map_err(|e| e.in_item(k))).collect()
}

impl<T: Interface> Interface for Vec<T> {
    fn interface() -> Ui {
        Ui::list(T::interface())
    }
    fn to_json(&self) -> Json {
        Json::Arr(self.iter().map(T::to_json).collect())
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        each(v)
    }
}

impl<T: Interface, const N: usize> Interface for [T; N] {
    fn interface() -> Ui {
        Ui::List { item: Box::new(T::interface()), min: Some(N as u64), max: Some(N as u64) }
    }
    fn to_json(&self) -> Json {
        Json::Arr(self.iter().map(T::to_json).collect())
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        let xs: Vec<T> = each(v)?;
        let n = xs.len();
        xs.try_into().map_err(|_| Error::new(format!("{n} members, not {N}")))
    }
}

impl<T: Interface + Eq + Hash> Interface for HashSet<T> {
    fn interface() -> Ui {
        Ui::Set { item: Box::new(T::interface()) }
    }
    fn to_json(&self) -> Json {
        Json::Arr(self.iter().map(T::to_json).collect())
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        let mut out = HashSet::new();
        for (k, x) in each::<T>(v)?.into_iter().enumerate() {
            if !out.insert(x) {
                return Err(Error::new("this member is there twice").in_item(k));
            }
        }
        Ok(out)
    }
}

impl<T: Interface + Ord> Interface for BTreeSet<T> {
    fn interface() -> Ui {
        Ui::Set { item: Box::new(T::interface()) }
    }
    fn to_json(&self) -> Json {
        Json::Arr(self.iter().map(T::to_json).collect())
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        let mut out = BTreeSet::new();
        for (k, x) in each::<T>(v)?.into_iter().enumerate() {
            if !out.insert(x) {
                return Err(Error::new("this member is there twice").in_item(k));
            }
        }
        Ok(out)
    }
}

/// The pairs of a map: a list of `[key, value]`.
fn pairs<K: Interface, V: Interface>(v: &Json) -> Result<Vec<(K, V)>, Error> {
    items(v)?
        .iter()
        .enumerate()
        .map(|(k, x)| match x {
            Json::Arr(kv) if kv.len() == 2 => Ok((
                K::from_json(&kv[0]).map_err(|e| e.in_field("key").in_item(k))?,
                V::from_json(&kv[1]).map_err(|e| e.in_field("value").in_item(k))?,
            )),
            other => Err(Error::expected("[key, value]", other).in_item(k)),
        })
        .collect()
}

fn pair_json<'a, K: Interface + 'a, V: Interface + 'a>(it: impl Iterator<Item = (&'a K, &'a V)>) -> Json {
    Json::Arr(it.map(|(k, v)| Json::Arr(vec![k.to_json(), v.to_json()])).collect())
}

impl<K: Interface + Eq + Hash, V: Interface> Interface for HashMap<K, V> {
    fn interface() -> Ui {
        Ui::Map { key: Box::new(K::interface()), value: Box::new(V::interface()) }
    }
    fn to_json(&self) -> Json {
        pair_json(self.iter())
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        let mut out = HashMap::new();
        for (k, (key, value)) in pairs::<K, V>(v)?.into_iter().enumerate() {
            if out.insert(key, value).is_some() {
                return Err(Error::new("this key is there twice").in_item(k));
            }
        }
        Ok(out)
    }
}

impl<K: Interface + Ord, V: Interface> Interface for BTreeMap<K, V> {
    fn interface() -> Ui {
        Ui::Map { key: Box::new(K::interface()), value: Box::new(V::interface()) }
    }
    fn to_json(&self) -> Json {
        pair_json(self.iter())
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        let mut out = BTreeMap::new();
        for (k, (key, value)) in pairs::<K, V>(v)?.into_iter().enumerate() {
            if out.insert(key, value).is_some() {
                return Err(Error::new("this key is there twice").in_item(k));
            }
        }
        Ok(out)
    }
}

/// The map store of generated code (`graph_runtime::Map`): its pairs, as a map's are.
#[cfg(feature = "stores")]
impl<K: Interface + Ord + Hash + Clone, V: Interface + Clone> Interface for graph_runtime::Map<K, V> {
    fn interface() -> Ui {
        Ui::Map { key: Box::new(K::interface()), value: Box::new(V::interface()) }
    }
    fn to_json(&self) -> Json {
        pair_json(self.iter())
    }
    fn from_json(v: &Json) -> Result<Self, Error> {
        let mut out = graph_runtime::Map::new();
        for (k, (key, value)) in pairs::<K, V>(v)?.into_iter().enumerate() {
            if out.contains_key(&key) {
                return Err(Error::new("this key is there twice").in_item(k));
            }
            out = out.insert(key, value);
        }
        Ok(out)
    }
}

macro_rules! tuples {
    ($(($($t:ident $k:tt),+))*) => {$(
        impl<$($t: Interface),+> Interface for ($($t,)+) {
            fn interface() -> Ui {
                Ui::Tuple(vec![$($t::interface()),+])
            }
            fn to_json(&self) -> Json {
                Json::Arr(vec![$(self.$k.to_json()),+])
            }
            fn from_json(v: &Json) -> Result<Self, Error> {
                let xs = items(v)?;
                let n = [$($k),+].len();
                if xs.len() != n {
                    return Err(Error::new(format!("{} members, not {n}", xs.len())));
                }
                Ok(($($t::from_json(&xs[$k]).map_err(|e| e.in_item($k))?,)+))
            }
        }
    )*};
}
tuples! {
    (A 0) (A 0, B 1) (A 0, B 1, C 2) (A 0, B 1, C 2, D 3) (A 0, B 1, C 2, D 3, E 4)
    (A 0, B 1, C 2, D 3, E 4, F 5) (A 0, B 1, C 2, D 3, E 4, F 5, G 6)
    (A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7)
}

/// Exact numbers (`num-rational`, as generated code names them through graph-std): a text
/// `"n"`, `"n/d"` or a decimal `"2.5"`, never rounded.
#[cfg(feature = "num")]
mod num {
    use super::*;
    use num_bigint::BigInt;
    use num_rational::{BigRational, Ratio};

    /// `(numerator, denominator)` of an exact number as written.
    fn parts(v: &Json) -> Result<(BigInt, BigInt), Error> {
        let t = match v {
            Json::Num(t) | Json::Str(t) => t.trim(),
            other => return Err(Error::expected("an exact number (\"n/d\")", other)),
        };
        let bad = || Error::new(format!("{t} is not an exact number (3, -7/2 or 2.5)"));
        let int = |s: &str| s.parse::<BigInt>().map_err(|_| bad());
        if let Some((n, d)) = t.split_once('/') {
            let d = int(d.trim())?;
            if d == BigInt::from(0) {
                return Err(Error::new("the denominator is 0"));
            }
            return Ok((int(n.trim())?, d));
        }
        if let Some((whole, frac)) = t.split_once('.') {
            if frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit()) {
                return Err(bad());
            }
            let n = int(&format!("{whole}{frac}"))?;
            return Ok((n, BigInt::from(10).pow(frac.len() as u32)));
        }
        Ok((int(t)?, BigInt::from(1)))
    }

    fn text(n: impl fmt::Display, d: impl fmt::Display) -> Json {
        let d = d.to_string();
        Json::Str(if d == "1" { n.to_string() } else { format!("{n}/{d}") })
    }

    impl Interface for BigInt {
        fn interface() -> Ui {
            Ui::Int { ty: "BigInt".into(), min: None, max: None }
        }
        fn to_json(&self) -> Json {
            Json::Str(self.to_string())
        }
        fn from_json(v: &Json) -> Result<Self, Error> {
            whole_digits(v)?.parse().map_err(|_| Error::new("not a whole number"))
        }
    }

    impl Interface for BigRational {
        fn interface() -> Ui {
            Ui::Ratio { ty: "BigRational".into() }
        }
        fn to_json(&self) -> Json {
            text(self.numer(), self.denom())
        }
        fn from_json(v: &Json) -> Result<Self, Error> {
            let (n, d) = parts(v)?;
            Ok(BigRational::new(n, d))
        }
    }

    macro_rules! ratios {
        ($($t:ident)*) => {$(
            impl Interface for Ratio<$t> {
                fn interface() -> Ui {
                    Ui::Ratio { ty: concat!("Ratio<", stringify!($t), ">").into() }
                }
                fn to_json(&self) -> Json {
                    text(self.numer(), self.denom())
                }
                /// Reduced first, then each part must fit the type.
                fn from_json(v: &Json) -> Result<Self, Error> {
                    let (n, d) = parts(v)?;
                    let r = BigRational::new(n, d);
                    let fit = |x: &BigInt| {
                        $t::try_from(x.clone()).map_err(|_| {
                            Error::new(format!("{r} does not fit a Ratio<{}>", stringify!($t)))
                        })
                    };
                    Ok(Ratio::new_raw(fit(r.numer())?, fit(r.denom())?))
                }
            }
        )*};
    }
    ratios!(i32 i64 i128);
}
