//! The stores of numbers, Bools, characters and tags: the Rust value itself.
//!
//! A look at one is the value (they are small and `Copy`), its parts are the value, and
//! copying it is copying the value.

use crate::{tag, Known, FromKnown, Store};

macro_rules! plain_store {
    ($($t:ty),* $(,)?) => {$(
        impl Store for $t {
            type Look<'a> = $t;
            type Parts = $t;
            fn look(&self) -> $t {
                *self
            }
            fn make(parts: $t) -> $t {
                parts
            }
            fn from_look(look: $t) -> $t {
                look
            }
        }

        impl<K: Known<Data = $t>> FromKnown<K> for $t {
            const VALUE: $t = K::DATA;
        }
    )*};
}

plain_store!(
    i8, i16, i32, i64, u8, u16, u32, u64, f32, f64, bool, char, tag::None, tag::Missing,
    tag::NotUnique,
);

/// `T | None` is kept as an `Option<T>` (book, section 12).
impl<T: Store> Store for Option<T> {
    type Look<'a>
        = Option<T::Look<'a>>
    where
        T: 'a;
    type Parts = Option<T>;
    fn look(&self) -> Option<T::Look<'_>> {
        self.as_ref().map(Store::look)
    }
    fn make(parts: Option<T>) -> Self {
        parts
    }
    fn from_look(look: Option<T::Look<'_>>) -> Self {
        look.map(T::from_look)
    }
}
