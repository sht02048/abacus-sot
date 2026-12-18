use crate::bigint::BigInt;
use std::cmp::Ordering;
use std::fmt;

/// Exact fraction kept in lowest terms with a positive denominator.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Rational {
    num: BigInt,
    den: BigInt,
}

impl Default for Rational {
    fn default() -> Rational {
        Rational::zero()
    }
}

const EXTRA_BITS: usize = 6 * 64;

impl Rational {
    pub fn zero() -> Rational {
        Rational { num: BigInt::zero(), den: BigInt::one() }
    }

    pub fn from_i64(v: i64) -> Rational {
        Rational { num: BigInt::from_i64(v), den: BigInt::one() }
    }

    pub fn from_int(v: BigInt) -> Rational {
        Rational { num: v, den: BigInt::one() }
    }

    pub fn new(num: BigInt, den: BigInt) -> Rational {
        assert!(!den.is_zero(), "Rational with zero denominator");
        let (num, den) = if den.is_negative() { (num.neg(), den.neg()) } else { (num, den) };
        let g = num.gcd(&den);
        if g == BigInt::one() || num.is_zero() {
            if num.is_zero() {
                return Rational::zero();
            }
            return Rational { num, den };
        }
        Rational { num: num.divrem(&g).0, den: den.divrem(&g).0 }
    }

    /// `digits / 10^scale`, where `digits` is an optionally signed decimal integer string.
    pub fn from_decimal(digits: &str, scale: u32) -> Option<Rational> {
        Some(Rational::new(BigInt::parse(digits)?, BigInt::pow10(scale)))
    }

    pub fn numer(&self) -> &BigInt {
        &self.num
    }

    pub fn denom(&self) -> &BigInt {
        &self.den
    }

    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    pub fn signum(&self) -> i32 {
        self.num.signum()
    }

    pub fn is_integer(&self) -> bool {
        self.den == BigInt::one()
    }

    pub fn add(&self, o: &Rational) -> Rational {
        if self.den == o.den {
            return Rational::new(self.num.add(&o.num), self.den.clone());
        }
        Rational::new(self.num.mul(&o.den).add(&o.num.mul(&self.den)), self.den.mul(&o.den))
    }

    pub fn sub(&self, o: &Rational) -> Rational {
        self.add(&o.neg())
    }

    pub fn mul(&self, o: &Rational) -> Rational {
        Rational::new(self.num.mul(&o.num), self.den.mul(&o.den))
    }

    pub fn div(&self, o: &Rational) -> Rational {
        Rational::new(self.num.mul(&o.den), self.den.mul(&o.num))
    }

    pub fn neg(&self) -> Rational {
        Rational { num: self.num.neg(), den: self.den.clone() }
    }

    pub fn abs(&self) -> Rational {
        Rational { num: self.num.abs(), den: self.den.clone() }
    }

    /// Reciprocal; zero stays zero.
    pub fn inv(&self) -> Rational {
        if self.is_zero() {
            return self.clone();
        }
        Rational::new(self.den.clone(), self.num.clone())
    }

    fn scaled(&self, places: i32) -> (BigInt, BigInt) {
        let scale = BigInt::pow10(places.unsigned_abs());
        if places >= 0 {
            (self.num.mul(&scale), self.den.clone())
        } else {
            (self.num.clone(), self.den.mul(&scale))
        }
    }

    fn unscaled(whole: BigInt, places: i32) -> Rational {
        let scale = BigInt::pow10(places.unsigned_abs());
        if places >= 0 {
            Rational::new(whole, scale)
        } else {
            Rational::from_int(whole.mul(&scale))
        }
    }

    /// Decimal round half away from zero at `places` (negative rounds to tens, hundreds...).
    pub fn roundto(&self, places: i32) -> Rational {
        let (n, d) = self.scaled(places);
        let (mut whole, rem) = n.divrem(&d);
        if rem.shl(1).cmp_abs(&d) != Ordering::Less {
            whole = if n.is_negative() { whole.sub(&BigInt::one()) } else { whole.add(&BigInt::one()) };
        }
        Rational::unscaled(whole, places)
    }

    pub fn truncate(&self, places: i32) -> Rational {
        let (n, d) = self.scaled(places);
        Rational::unscaled(n.divrem(&d).0, places)
    }

    pub fn floor(&self) -> Rational {
        let (q, r) = self.num.divrem(&self.den);
        Rational::from_int(if r.is_negative() { q.sub(&BigInt::one()) } else { q })
    }

    pub fn ceil(&self) -> Rational {
        let (q, r) = self.num.divrem(&self.den);
        Rational::from_int(if !r.is_zero() && !r.is_negative() { q.add(&BigInt::one()) } else { q })
    }

    /// Fixed-point text with exactly `precision` decimals, rounded the way the original
    /// printed amounts: the fraction is first rounded to a binary float of
    /// `bits(num) + bits(den) + 768` bits (nearest, ties to even), and that binary value
    /// is then rounded to `precision` decimals with ties to even.
    pub fn to_fixed(&self, precision: u16) -> String {
        let prec = precision as u32;
        let total_bits = self.num.bit_len() + EXTRA_BITS + self.den.bit_len() + EXTRA_BITS;
        let n = self.num.abs();
        let d = &self.den;
        let digits = if n.is_zero() {
            BigInt::zero()
        } else {
            let mut e = n.bit_len() as i64 - d.bit_len() as i64 - total_bits as i64;
            let (mut big_n, mut big_d) = shift_pair(&n, d, e);
            if big_n.cmp(&big_d.shl(total_bits)) != Ordering::Less {
                e += 1;
                let p = shift_pair(&n, d, e);
                big_n = p.0;
                big_d = p.1;
            }
            let (mut m, r) = big_n.divrem(&big_d);
            match r.shl(1).cmp(&big_d) {
                Ordering::Greater => m = m.add(&BigInt::one()),
                Ordering::Equal if m.is_odd() => m = m.add(&BigInt::one()),
                _ => {}
            }
            let scaled = m.mul(&BigInt::pow10(prec));
            if e >= 0 {
                scaled.shl(e as usize)
            } else {
                let sh = (-e) as usize;
                let mut z = scaled.shr(sh);
                let half_bit = sh - 1;
                let has_half = scaled.shr(half_bit).is_odd();
                let below_half = scaled.low_bits_nonzero(half_bit);
                if has_half && (below_half || z.is_odd()) {
                    z = z.add(&BigInt::one());
                }
                z
            }
        };
        let mut s = digits.abs_decimal();
        if prec > 0 {
            let p = prec as usize;
            if s.len() <= p {
                s = format!("{}{}", "0".repeat(p + 1 - s.len()), s);
            }
            s.insert(s.len() - p, '.');
        }
        if self.num.is_negative() {
            s.insert(0, '-');
        }
        s
    }

    pub fn to_decimal_exact(&self) -> Option<String> {
        let mut d = self.den.clone();
        let mut twos = 0u32;
        let mut fives = 0u32;
        let two = BigInt::from_u64(2);
        let five = BigInt::from_u64(5);
        loop {
            let (q, r) = d.divrem(&two);
            if !r.is_zero() {
                break;
            }
            d = q;
            twos += 1;
        }
        loop {
            let (q, r) = d.divrem(&five);
            if !r.is_zero() {
                break;
            }
            d = q;
            fives += 1;
        }
        if d != BigInt::one() {
            return None;
        }
        Some(self.to_fixed(twos.max(fives) as u16))
    }
}

fn shift_pair(n: &BigInt, d: &BigInt, e: i64) -> (BigInt, BigInt) {
    if e <= 0 {
        (n.shl((-e) as usize), d.clone())
    } else {
        (n.clone(), d.shl(e as usize))
    }
}

impl Ord for Rational {
    fn cmp(&self, o: &Rational) -> Ordering {
        if self.den == o.den {
            return self.num.cmp(&o.num);
        }
        self.num.mul(&o.den).cmp(&o.num.mul(&self.den))
    }
}

impl PartialOrd for Rational {
    fn partial_cmp(&self, o: &Rational) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl fmt::Debug for Rational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.num, self.den)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(s: &str) -> Rational {
        let (int, frac) = s.split_once('.').unwrap_or((s, ""));
        Rational::from_decimal(&format!("{}{}", int, frac), frac.len() as u32).unwrap()
    }

    #[test]
    fn roundto_is_half_away_from_zero() {
        assert_eq!(r("0.125").roundto(2), r("0.13"));
        assert_eq!(r("-0.125").roundto(2), r("-0.13"));
        assert_eq!(r("0.124").roundto(2), r("0.12"));
        assert_eq!(r("1250").roundto(-2), r("1300"));
    }

    #[test]
    fn truncate_floor_ceil() {
        assert_eq!(r("-1.239").truncate(2), r("-1.23"));
        assert_eq!(r("-1.5").floor(), r("-2"));
        assert_eq!(r("-1.5").ceil(), r("-1"));
        assert_eq!(r("1.5").ceil(), r("2"));
    }

    #[test]
    fn fixed_point_uses_binary_ties() {
        assert_eq!(r("0.125").to_fixed(2), "0.12");
        assert_eq!(r("0.375").to_fixed(2), "0.38");
        assert_eq!(r("0.015").to_fixed(2), "0.01");
        assert_eq!(r("0.025").to_fixed(2), "0.02");
        assert_eq!(r("0.045").to_fixed(2), "0.05");
        assert_eq!(r("2.675").to_fixed(2), "2.67");
        assert_eq!(r("-0.001").to_fixed(2), "-0.00");
        assert_eq!(Rational::new(BigInt::from_i64(1), BigInt::from_i64(3)).to_fixed(6), "0.333333");
        assert_eq!(r("123456789012345678901234567890.12").to_fixed(2), "123456789012345678901234567890.12");
        assert_eq!(r("5").to_fixed(0), "5");
    }
}
