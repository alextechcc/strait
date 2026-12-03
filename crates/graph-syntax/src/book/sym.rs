//! Names kept once (DESIGN_OPTIMIZER §12, J): every name of the syntax tree is a [`Sym`], the
//! one copy of its text the process keeps. Two names are the same name exactly when they are
//! the same `Sym`: compared, hashed and kept as a number, never as text. A `Sym` reads as its
//! text (`Deref<Target = str>`), and orders as its text does, so a sorted set of names is in
//! the order of their spellings, as a set of texts is.
//!
//! The texts are never let go of: a program has a bounded number of distinct names, and a
//! name's text is then an address no other value can have, which `Sym::of` uses to know a
//! name's text without comparing it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Mutex;

/// What is kept of one name: its number and its text.
pub struct SymData {
    id: u32,
    text: &'static str,
}

/// A name, kept once (see the module).
#[derive(Clone, Copy)]
pub struct Sym(&'static SymData);

/// Every name kept, by its text (shared by every thread: a syntax tree made on one thread
/// may be read on another).
static TABLE: Mutex<Option<(HashMap<&'static str, &'static SymData>, u32)>> = Mutex::new(None);

/// How many entries the per-thread table of names asked by their address keeps.
const NEAR: usize = 2048;

thread_local! {
    /// The names this thread has asked by text (no lock to find one asked before).
    static SEEN: RefCell<HashMap<&'static str, Sym, Fx>> = RefCell::new(HashMap::default());
    /// Names asked by the address of their text: a text kept here is a name's own (never let
    /// go of), so an address and length found here are that name, with nothing compared.
    static BY_ADDR: [Cell<Option<Sym>>; NEAR] = const { [const { Cell::new(None) }; NEAR] };
    /// Other texts asked by their address, each with the name it was (compared again).
    static OTHER: [Cell<Option<(usize, Sym)>>; NEAR] = const { [const { Cell::new(None) }; NEAR] };
}

/// FxHash (as rustc's): the texts hashed here are names, short and not chosen to collide.
#[derive(Default, Clone, Copy)]
pub struct FxHasher(u64);
impl std::hash::Hasher for FxHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for c in bytes.chunks(8) {
            let mut b = [0u8; 8];
            b[..c.len()].copy_from_slice(c);
            self.0 = (self.0.rotate_left(5) ^ u64::from_le_bytes(b)).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
        }
    }
    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.0 = (self.0.rotate_left(5) ^ i as u64).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    #[inline]
    fn finish(&self) -> u64 {
        self.0.rotate_left(26)
    }
}
type Fx = std::hash::BuildHasherDefault<FxHasher>;

impl Sym {
    /// The name spelt `s`, kept the first time it is asked.
    pub fn new(s: &str) -> Sym {
        if let Some(x) = SEEN.with(|m| m.borrow().get(s).copied()) {
            return x;
        }
        let x = {
            let mut t = TABLE.lock().unwrap_or_else(|e| e.into_inner());
            let (map, next) = t.get_or_insert_with(|| (HashMap::new(), 0));
            match map.get(s) {
                Some(d) => Sym(d),
                None => {
                    let text: &'static str = Box::leak(s.to_string().into_boxed_str());
                    let d: &'static SymData = Box::leak(Box::new(SymData { id: *next, text }));
                    *next += 1;
                    map.insert(text, d);
                    Sym(d)
                }
            }
        };
        SEEN.with(|m| m.borrow_mut().insert(x.0.text, x));
        x
    }

    /// The name spelt `s`, as `new`; when `s` is a name's own text (read from a `Sym`), found
    /// by its address alone.
    #[inline]
    pub fn of(s: &str) -> Sym {
        let i = ((s.as_ptr() as usize) >> 3).wrapping_mul(0x9e37_79b9) % NEAR;
        let hit = BY_ADDR.with(|t| match t[i].get() {
            Some(x) if std::ptr::eq(x.0.text.as_ptr(), s.as_ptr()) && x.0.text.len() == s.len() => Some(x),
            _ => None,
        });
        if let Some(x) = hit {
            return x;
        }
        // (a text kept elsewhere, `"id"` written in the compiler, or a name's text in a
        // `String`: found by its address, the text compared, since another text may be at
        // that address later)
        let hit = OTHER.with(|t| match t[i].get() {
            Some((p, x)) if p == s.as_ptr() as usize && x.0.text == s => Some(x),
            _ => None,
        });
        if let Some(x) = hit {
            return x;
        }
        let x = Sym::new(s);
        // (only where `s` is the name's own text: any other address may later hold another text)
        if std::ptr::eq(x.0.text.as_ptr(), s.as_ptr()) {
            BY_ADDR.with(|t| t[i].set(Some(x)));
        } else {
            OTHER.with(|t| t[i].set(Some((s.as_ptr() as usize, x))));
        }
        x
    }

    /// The name's number: the same for the same name in every thread of the process.
    #[inline]
    pub fn id(self) -> u32 {
        self.0.id
    }

    #[inline]
    pub fn as_str(&self) -> &'static str {
        self.0.text
    }
}

impl Default for Sym {
    fn default() -> Sym {
        Sym::new("")
    }
}

impl std::ops::Deref for Sym {
    type Target = str;
    #[inline]
    fn deref(&self) -> &str {
        self.0.text
    }
}

impl AsRef<str> for Sym {
    fn as_ref(&self) -> &str {
        self.0.text
    }
}

impl PartialEq for Sym {
    #[inline]
    fn eq(&self, o: &Sym) -> bool {
        std::ptr::eq(self.0, o.0)
    }
}
impl Eq for Sym {}

impl std::hash::Hash for Sym {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        h.write_u32(self.0.id)
    }
}

impl PartialOrd for Sym {
    fn partial_cmp(&self, o: &Sym) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Sym {
    /// As their texts order.
    fn cmp(&self, o: &Sym) -> std::cmp::Ordering {
        if self == o {
            std::cmp::Ordering::Equal
        } else {
            self.0.text.cmp(o.0.text)
        }
    }
}

impl PartialEq<str> for Sym {
    fn eq(&self, o: &str) -> bool {
        self.0.text == o
    }
}
impl PartialEq<&str> for Sym {
    fn eq(&self, o: &&str) -> bool {
        self.0.text == *o
    }
}
impl PartialEq<String> for Sym {
    fn eq(&self, o: &String) -> bool {
        self.0.text == o.as_str()
    }
}
impl PartialEq<Sym> for str {
    fn eq(&self, o: &Sym) -> bool {
        self == o.0.text
    }
}
impl PartialEq<Sym> for &str {
    fn eq(&self, o: &Sym) -> bool {
        *self == o.0.text
    }
}
impl PartialEq<Sym> for String {
    fn eq(&self, o: &Sym) -> bool {
        self.as_str() == o.0.text
    }
}

impl std::fmt::Display for Sym {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.0.text, f)
    }
}
impl std::fmt::Debug for Sym {
    /// As a text is shown (`"name"`), so the tree shows as it did when a name was a text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.0.text, f)
    }
}

impl From<&str> for Sym {
    fn from(s: &str) -> Sym {
        Sym::new(s)
    }
}
impl From<String> for Sym {
    fn from(s: String) -> Sym {
        Sym::new(&s)
    }
}
impl From<&String> for Sym {
    fn from(s: &String) -> Sym {
        Sym::new(s)
    }
}
impl From<Sym> for String {
    fn from(s: Sym) -> String {
        s.0.text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::Sym;

    #[test]
    fn a_name_is_kept_once() {
        let a = Sym::new("width");
        let b = Sym::new(&String::from("width"));
        assert!(a == b && a.id() == b.id());
        assert_eq!(Sym::of(a.as_str()), a);
        assert_eq!(Sym::of(&String::from("width")), a);
        assert!(Sym::new("a") < Sym::new("b") && Sym::new("b") > Sym::new("a"));
        assert_eq!(format!("{:?} {}", a, a), "\"width\" width");
        let t = std::thread::spawn(|| Sym::new("width").id()).join().unwrap();
        assert_eq!(t, a.id());
    }
}
