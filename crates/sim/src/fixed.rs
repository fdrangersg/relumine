//! Q16.16 fixed-point number.
//!
//! Every operation saturates instead of wrapping or panicking, so results do
//! not depend on the build profile. Division by zero panics in all profiles.

use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fx(i32);

impl Fx {
    pub const FRAC_BITS: u32 = 16;
    pub const ZERO: Fx = Fx(0);
    pub const ONE: Fx = Fx(1 << Self::FRAC_BITS);
    pub const MIN: Fx = Fx(i32::MIN);
    pub const MAX: Fx = Fx(i32::MAX);

    /// Largest whole number representable without saturating.
    pub const MAX_INT: i32 = i32::MAX >> Self::FRAC_BITS;

    pub const fn from_raw(raw: i32) -> Fx {
        Fx(raw)
    }

    /// The underlying Q16.16 bits. This is what crosses the FFI boundary;
    /// the presentation layer divides by 65536 to get a float.
    pub const fn raw(self) -> i32 {
        self.0
    }

    pub const fn from_int(value: i32) -> Fx {
        Fx(saturate((value as i64) << Self::FRAC_BITS))
    }

    /// `num / den`, truncated toward zero. Panics if `den` is zero.
    pub const fn from_ratio(num: i32, den: i32) -> Fx {
        Fx(saturate(((num as i64) << Self::FRAC_BITS) / den as i64))
    }

    /// Whole part, rounded toward negative infinity.
    pub const fn floor(self) -> i32 {
        self.0 >> Self::FRAC_BITS
    }

    pub const fn abs(self) -> Fx {
        Fx(self.0.saturating_abs())
    }

    /// The value halfway between `self` and `other`, rounded toward negative
    /// infinity. Never overflows.
    pub const fn midpoint(self, other: Fx) -> Fx {
        Fx(((self.0 as i64 + other.0 as i64) >> 1) as i32)
    }
}

const fn saturate(wide: i64) -> i32 {
    if wide > i32::MAX as i64 {
        i32::MAX
    } else if wide < i32::MIN as i64 {
        i32::MIN
    } else {
        wide as i32
    }
}

impl Add for Fx {
    type Output = Fx;
    fn add(self, rhs: Fx) -> Fx {
        Fx(self.0.saturating_add(rhs.0))
    }
}

impl Sub for Fx {
    type Output = Fx;
    fn sub(self, rhs: Fx) -> Fx {
        Fx(self.0.saturating_sub(rhs.0))
    }
}

impl Neg for Fx {
    type Output = Fx;
    fn neg(self) -> Fx {
        Fx(self.0.saturating_neg())
    }
}

impl AddAssign for Fx {
    fn add_assign(&mut self, rhs: Fx) {
        *self = *self + rhs;
    }
}

impl SubAssign for Fx {
    fn sub_assign(&mut self, rhs: Fx) {
        *self = *self - rhs;
    }
}

/// Fixed-point product, rounded toward negative infinity.
impl Mul for Fx {
    type Output = Fx;
    fn mul(self, rhs: Fx) -> Fx {
        Fx(saturate((self.0 as i64 * rhs.0 as i64) >> Self::FRAC_BITS))
    }
}

impl Mul<i32> for Fx {
    type Output = Fx;
    fn mul(self, rhs: i32) -> Fx {
        Fx(saturate(self.0 as i64 * rhs as i64))
    }
}

/// Fixed-point quotient, truncated toward zero. Panics if `rhs` is zero.
impl Div for Fx {
    type Output = Fx;
    fn div(self, rhs: Fx) -> Fx {
        Fx(saturate(
            ((self.0 as i64) << Self::FRAC_BITS) / rhs.0 as i64,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn int_round_trip() {
        assert_eq!(Fx::from_int(0), Fx::ZERO);
        assert_eq!(Fx::from_int(1), Fx::ONE);
        assert_eq!(Fx::from_int(-7).floor(), -7);
        assert_eq!(Fx::from_int(Fx::MAX_INT).floor(), Fx::MAX_INT);
    }

    #[test]
    fn ratio_is_exact_for_representable_values() {
        assert_eq!(Fx::from_ratio(240, 60), Fx::from_int(4));
        assert_eq!(Fx::from_ratio(1, 2).raw(), 1 << 15);
        assert_eq!(Fx::from_ratio(-1, 2).raw(), -(1 << 15));
    }

    #[test]
    fn ratio_truncates_toward_zero() {
        assert_eq!(Fx::from_ratio(1, 3).raw(), 21845);
        assert_eq!(Fx::from_ratio(-1, 3).raw(), -21845);
    }

    #[test]
    fn add_sub_neg() {
        let a = Fx::from_ratio(3, 2);
        let b = Fx::from_ratio(1, 4);
        assert_eq!(a + b, Fx::from_ratio(7, 4));
        assert_eq!(a - b, Fx::from_ratio(5, 4));
        assert_eq!(-a, Fx::from_ratio(-3, 2));
        assert_eq!((-a).abs(), a);
    }

    #[test]
    fn mul_and_div() {
        let a = Fx::from_ratio(3, 2);
        assert_eq!(a * Fx::from_int(4), Fx::from_int(6));
        assert_eq!(a * a, Fx::from_ratio(9, 4));
        assert_eq!(a * -2, Fx::from_int(-3));
        assert_eq!(Fx::from_int(6) / Fx::from_int(4), a);
        assert_eq!(Fx::from_int(-6) / Fx::from_int(4), -a);
    }

    #[test]
    fn mul_rounds_toward_negative_infinity() {
        let tiny = Fx::from_raw(1);
        let half = Fx::from_ratio(1, 2);
        assert_eq!((tiny * half).raw(), 0);
        assert_eq!((-tiny * half).raw(), -1);
    }

    #[test]
    fn arithmetic_saturates() {
        assert_eq!(Fx::MAX + Fx::ONE, Fx::MAX);
        assert_eq!(Fx::MIN - Fx::ONE, Fx::MIN);
        assert_eq!(-Fx::MIN, Fx::MAX);
        assert_eq!(Fx::MIN.abs(), Fx::MAX);
        assert_eq!(Fx::from_int(i32::MAX), Fx::MAX);
        assert_eq!(Fx::from_int(i32::MIN), Fx::MIN);
        assert_eq!(Fx::MAX * Fx::MAX, Fx::MAX);
        assert_eq!(Fx::MAX * -2, Fx::MIN);
        assert_eq!(Fx::MAX / Fx::from_raw(1), Fx::MAX);
    }

    #[test]
    fn midpoint_never_overflows() {
        assert_eq!(
            Fx::from_int(2).midpoint(Fx::from_int(5)),
            Fx::from_ratio(7, 2)
        );
        assert_eq!(Fx::from_int(-3).midpoint(Fx::from_int(3)), Fx::ZERO);
        assert_eq!(Fx::MAX.midpoint(Fx::MAX), Fx::MAX);
        assert_eq!(Fx::MIN.midpoint(Fx::MIN), Fx::MIN);
        assert_eq!(Fx::from_raw(1).midpoint(Fx::from_raw(2)).raw(), 1);
        assert_eq!(Fx::from_raw(-1).midpoint(Fx::from_raw(-2)).raw(), -2);
    }

    #[test]
    fn ordering_follows_value() {
        assert!(Fx::from_int(-1) < Fx::ZERO);
        assert!(Fx::from_ratio(1, 3) < Fx::from_ratio(1, 2));
        assert_eq!(
            Fx::from_int(5).clamp(Fx::ZERO, Fx::from_int(3)),
            Fx::from_int(3)
        );
    }
}
