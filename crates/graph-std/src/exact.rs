//! Comparing numbers of different kinds exactly as the program runs (book section 2:
//! "Comparing an exact number with a float compares the two exactly").

use core::cmp::Ordering;

/// `i` compared with `f`, exactly: `None` when `f` is not a number (`Unordered`).
pub fn cmp_int_float(i: i128, f: f64) -> Option<Ordering> {
    if f.is_nan() {
        return None;
    }
    // 2^127: every float at or above it is above every `i128`, and below -2^127 below
    const TWO_127: f64 = 170141183460469231731687303715884105728.0;
    if f >= TWO_127 {
        return Some(Ordering::Less);
    }
    if f < -TWO_127 {
        return Some(Ordering::Greater);
    }
    // within range, the whole part of a float converts exactly: `as` takes it (toward
    // zero), and it converts back exactly (no `std`, so no `f64::trunc`)
    let ti = f as i128;
    let t = ti as f64;
    match i.cmp(&ti) {
        Ordering::Equal => {
            let frac = f - t;
            Some(if frac > 0.0 {
                Ordering::Less
            } else if frac < 0.0 {
                Ordering::Greater
            } else {
                Ordering::Equal
            })
        }
        o => Some(o),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exactly() {
        assert_eq!(cmp_int_float(2, 2.5), Some(Ordering::Less));
        assert_eq!(cmp_int_float(3, 2.5), Some(Ordering::Greater));
        assert_eq!(cmp_int_float(-2, -2.5), Some(Ordering::Greater));
        assert_eq!(cmp_int_float(2, 2.0), Some(Ordering::Equal));
        assert_eq!(cmp_int_float(0, f64::NAN), None);
        assert_eq!(
            cmp_int_float(i128::MAX, f64::INFINITY),
            Some(Ordering::Less)
        );
        assert_eq!(
            cmp_int_float(i128::MIN, f64::NEG_INFINITY),
            Some(Ordering::Greater)
        );
        // 2^53 + 1 is not a float; the nearest, 2^53, is below it
        assert_eq!(
            cmp_int_float((1i128 << 53) + 1, (1u64 << 53) as f64),
            Some(Ordering::Greater)
        );
        assert_eq!(
            cmp_int_float(i64::MAX as i128, i64::MAX as f64),
            Some(Ordering::Less)
        );
    }
}
