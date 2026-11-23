//! Exact numbers that are not whole (book: "What the compiler makes"): the `num-rational`
//! crate's `Ratio`, which generated code names through this crate.
//!
//! A value whose numerator and denominator the compiler can bound is a `Ratio<i32>`,
//! `Ratio<i64>` or `Ratio<i128>`: the narrowest whose integers hold every numerator and
//! denominator the value and the work making it reach, so its arithmetic cannot overflow. A
//! known one is a `const`, made with `Ratio::new_raw` (a `const fn`). A value nothing bounds
//! is a [`BigRational`].

pub use num_rational::Ratio;
#[cfg(feature = "alloc")]
pub use num_bigint::BigInt;
#[cfg(feature = "alloc")]
pub use num_rational::BigRational;

/// The same number with wider integers (`Ratio<i32>` to `Ratio<i64>`, or to a
/// [`BigRational`]): the numerator and denominator are already in lowest terms.
pub fn widen<A: Copy, B: From<A>>(r: Ratio<A>) -> Ratio<B> {
    Ratio::new_raw(B::from(*r.numer()), B::from(*r.denom()))
}

/// The same number with narrower integers, where the compiler has proven it fits.
///
/// # Panics
///
/// When it does not fit: the compiler only writes this where it does.
pub fn narrow<A: Clone, B: TryFrom<A>>(r: &Ratio<A>) -> Ratio<B> {
    let fit = |x: &A| {
        B::try_from(x.clone())
            .ok()
            .expect("the compiler proved this number fits")
    };
    Ratio::new_raw(fit(r.numer()), fit(r.denom()))
}

/// The size of a number: `Ratio` has `abs` through `num-traits`' `Signed`, which generated
/// code does not import.
pub fn abs<T>(r: &Ratio<T>) -> Ratio<T>
where
    Ratio<T>: num_traits::Signed,
{
    num_traits::Signed::abs(r)
}

/// `a < b`, `a <= b` and `a == b` on [`BigRational`]s, each read where it is: a borrow of a
/// borrow is taken as the borrow (Rust's own `<` does not see through one).
#[cfg(feature = "alloc")]
pub fn lt(a: &BigRational, b: &BigRational) -> bool {
    a < b
}
#[cfg(feature = "alloc")]
#[doc(hidden)]
pub fn le(a: &BigRational, b: &BigRational) -> bool {
    a <= b
}
#[cfg(feature = "alloc")]
#[doc(hidden)]
pub fn eq(a: &BigRational, b: &BigRational) -> bool {
    a == b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widening_and_narrowing_keep_the_number() {
        let third: Ratio<i32> = Ratio::new_raw(1, 3);
        let wide: Ratio<i64> = widen(third);
        assert_eq!(wide, Ratio::new(2, 6));
        let back: Ratio<i32> = narrow(&wide);
        assert_eq!(back, third);
        #[cfg(feature = "alloc")]
        {
            let big: BigRational = widen(third);
            assert_eq!(big.to_string(), "1/3");
            let small: Ratio<i64> = narrow(&big);
            assert_eq!(small, Ratio::new(1, 3));
        }
    }
}
