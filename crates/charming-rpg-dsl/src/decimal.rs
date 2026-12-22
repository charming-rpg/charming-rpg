//! Exact decimal numbers, stored as whole thousandths (see Numbers with decimals in docs/engine/numbers.md, and Stable maths in AGENTS.md). No floating point is
//! used anywhere, so results are the same on every computer.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The number of thousandths in one.
const SCALE: i64 = 1000;

/// How a result is rounded (see Division and rounding in docs/engine/numbers.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rounding {
    /// Towards minus infinity.
    Floor,
    /// Towards plus infinity.
    Ceil,
    /// To the nearest, with halves away from zero.
    HalfAwayFromZero,
}

/// `n / d`, rounded. `d` is not 0.
fn divide(n: i128, d: i128, rounding: Rounding) -> i128 {
    let (q, r) = (n / d, n % d);
    if r == 0 {
        return q;
    }
    // The exact quotient is between q and the next whole number away from 0.
    let negative = (n < 0) != (d < 0);
    let away = if negative { q - 1 } else { q + 1 };
    match rounding {
        Rounding::Floor => q.min(away),
        Rounding::Ceil => q.max(away),
        Rounding::HalfAwayFromZero => {
            if 2 * r.abs() >= d.abs() {
                away
            } else {
                q
            }
        }
    }
}

/// A number with up to 3 decimal places.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Decimal(i64);

impl Decimal {
    pub const ZERO: Decimal = Decimal(0);

    pub fn from_int(n: i64) -> Option<Self> {
        n.checked_mul(SCALE).map(Decimal)
    }

    /// The whole number, if this is one.
    pub fn to_int(self) -> Option<i64> {
        (self.0 % SCALE == 0).then_some(self.0 / SCALE)
    }

    /// The number in whole thousandths, as it is stored.
    pub fn thousandths(self) -> i64 {
        self.0
    }

    pub const fn from_thousandths(n: i64) -> Self {
        Decimal(n)
    }

    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Decimal)
    }

    pub fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Decimal)
    }

    pub fn checked_neg(self) -> Option<Self> {
        self.0.checked_neg().map(Decimal)
    }

    /// Multiplies, rounding to 3 decimal places, half away from zero.
    pub fn checked_mul(self, other: Self) -> Option<Self> {
        let product = i128::from(self.0) * i128::from(other.0);
        let scale = i128::from(SCALE);
        let half = scale / 2;
        let rounded = if product >= 0 {
            (product + half) / scale
        } else {
            (product - half) / scale
        };
        i64::try_from(rounded).ok().map(Decimal)
    }

    /// Divides, rounding to 3 decimal places, half away from zero. `None`
    /// if `other` is 0 or the result is too large.
    pub fn checked_div(self, other: Self) -> Option<Self> {
        if other.0 == 0 {
            return None;
        }
        let n = i128::from(self.0) * i128::from(SCALE);
        let q = divide(n, i128::from(other.0), Rounding::HalfAwayFromZero);
        i64::try_from(q).ok().map(Decimal)
    }

    /// The remainder of `self / other`, with the sign of `other`, so that
    /// `self - self.rem(other)` is a whole number of `other`s, e.g. `-1 % 4`
    /// is 3 and `7 % -4` is -1. Exact, with no rounding. `None` if `other` is
    /// 0.
    pub fn checked_rem(self, other: Self) -> Option<Self> {
        if other.0 == 0 {
            return None;
        }
        let r = self.0.checked_rem(other.0)?;
        let r = if r != 0 && (r < 0) != (other.0 < 0) {
            r + other.0
        } else {
            r
        };
        Some(Decimal(r))
    }

    /// Rounds to a whole number.
    pub fn round_whole(self, rounding: Rounding) -> Option<Self> {
        let whole = divide(i128::from(self.0), i128::from(SCALE), rounding);
        i64::try_from(whole).ok().and_then(Decimal::from_int)
    }

    /// The exact quotient `self / other`, rounded to a whole number, without
    /// rounding it to 3 decimal places first. `None` if `other` is 0 or the
    /// result is too large.
    pub fn div_whole(self, other: Self, rounding: Rounding) -> Option<Self> {
        if other.0 == 0 {
            return None;
        }
        let whole = divide(i128::from(self.0), i128::from(other.0), rounding);
        i64::try_from(whole).ok().and_then(Decimal::from_int)
    }

    /// Parses decimal text, e.g. `40`, `-2`, `0.1`, `35.125`. More than 3
    /// decimal places is an error.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (negative, digits) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        let valid = |s: &str| s.chars().all(|c| c.is_ascii_digit());
        if whole.is_empty()
            || !valid(whole)
            || !valid(fraction)
            || (digits.contains('.') && fraction.is_empty())
        {
            return Err(format!("`{text}` is not a number"));
        }
        if fraction.len() > 3 {
            return Err(format!("`{text}` has more than 3 decimal places"));
        }
        let too_large = || format!("`{text}` is too large");
        let whole: i64 = whole.parse().map_err(|_| too_large())?;
        let padded = format!("{fraction:0<3}");
        let thousandths: i64 = padded.parse().map_err(|_| too_large())?;
        let value = whole
            .checked_mul(SCALE)
            .and_then(|w| w.checked_add(thousandths))
            .ok_or_else(too_large)?;
        Ok(Decimal(if negative { -value } else { value }))
    }
}

/// Shown without trailing zeros: `40`, `40.1`, `0.125`, `-2.5`.
impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let magnitude = self.0.unsigned_abs();
        let scale = SCALE.unsigned_abs();
        let whole = magnitude / scale;
        let fraction = magnitude % scale;
        if fraction == 0 {
            write!(f, "{sign}{whole}")
        } else {
            let digits = format!("{fraction:03}");
            write!(f, "{sign}{whole}.{}", digits.trim_end_matches('0'))
        }
    }
}

/// Stored as text, e.g. `"40.1"`, so the stored form is exact and readable.
impl Serialize for Decimal {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

/// Reads text, or a whole number, as a client may send one, and says
/// what it wanted of anything else, e.g. "expected a number as text, such
/// as \"40.1\"". The module in the browser, which reads only what the
/// server and the page write, and shows nobody its errors, keeps serde's
/// smaller reader (see Module budget in docs/page/module.md).
#[cfg(target_arch = "wasm32")]
impl<'de> Deserialize<'de> for Decimal {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Stored {
            Whole(i64),
            Text(String),
        }
        match Stored::deserialize(deserializer)? {
            Stored::Whole(n) => {
                Decimal::from_int(n).ok_or_else(|| serde::de::Error::custom("number too large"))
            }
            Stored::Text(t) => Decimal::parse(&t).map_err(serde::de::Error::custom),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<'de> Deserialize<'de> for Decimal {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Exact;

        impl serde::de::Visitor<'_> for Exact {
            type Value = Decimal;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a number as text, such as \"40.1\", or a whole number")
            }

            fn visit_i64<E: serde::de::Error>(self, n: i64) -> Result<Decimal, E> {
                Decimal::from_int(n).ok_or_else(|| E::custom("number too large"))
            }

            fn visit_u64<E: serde::de::Error>(self, n: u64) -> Result<Decimal, E> {
                i64::try_from(n)
                    .ok()
                    .and_then(Decimal::from_int)
                    .ok_or_else(|| E::custom("number too large"))
            }

            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Decimal, E> {
                Decimal::parse(text).map_err(E::custom)
            }
        }

        deserializer.deserialize_any(Exact)
    }
}

#[cfg(test)]
mod tests {
    use super::Decimal;

    fn d(s: &str) -> Decimal {
        Decimal::parse(s).unwrap()
    }

    #[test]
    fn parses_and_shows_without_trailing_zeros() {
        for (text, shown) in [
            ("40", "40"),
            ("40.1", "40.1"),
            ("0.125", "0.125"),
            ("-2.50", "-2.5"),
            ("0", "0"),
            ("-0.001", "-0.001"),
        ] {
            assert_eq!(d(text).to_string(), shown, "{text}");
        }
    }

    #[test]
    fn rejects_bad_text() {
        assert!(
            Decimal::parse("0.1234")
                .unwrap_err()
                .contains("more than 3 decimal places")
        );
        for bad in ["", ".5", "5.", "1.2.3", "abc", "--1", "1e3"] {
            assert!(Decimal::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn addition_is_exact() {
        assert_eq!(d("40").checked_add(d("0.1")), Some(d("40.1")));
        let mut total = Decimal::ZERO;
        for _ in 0..10 {
            total = total.checked_add(d("0.1")).unwrap();
        }
        assert_eq!(total, d("1"));
        assert_eq!(d("100").checked_sub(d("35.1")), Some(d("64.9")));
    }

    #[test]
    fn multiplication_rounds_half_away_from_zero() {
        assert_eq!(d("2.5").checked_mul(d("2")), Some(d("5")));
        assert_eq!(d("0.005").checked_mul(d("0.1")), Some(d("0.001")));
        assert_eq!(d("-0.005").checked_mul(d("0.1")), Some(d("-0.001")));
        assert_eq!(d("0.004").checked_mul(d("0.1")), Some(d("0")));
    }

    #[test]
    fn division_rounds_half_away_from_zero() {
        assert_eq!(d("3").checked_div(d("2")), Some(d("1.5")));
        assert_eq!(d("1").checked_div(d("3")), Some(d("0.333")));
        assert_eq!(d("2").checked_div(d("3")), Some(d("0.667")));
        assert_eq!(d("-2").checked_div(d("3")), Some(d("-0.667")));
        assert_eq!(d("0.001").checked_div(d("2")), Some(d("0.001")));
        assert_eq!(d("-0.001").checked_div(d("2")), Some(d("-0.001")));
        assert_eq!(d("1").checked_div(d("0")), None);
    }

    #[test]
    fn remainder_has_the_sign_of_the_divisor() {
        let rem = |a: &str, b: &str| d(a).checked_rem(d(b));
        assert_eq!(rem("7", "4"), Some(d("3")));
        assert_eq!(rem("8", "4"), Some(d("0")));
        assert_eq!(rem("-1", "4"), Some(d("3")));
        assert_eq!(rem("-8", "4"), Some(d("0")));
        assert_eq!(rem("7", "-4"), Some(d("-1")));
        assert_eq!(rem("-7", "-4"), Some(d("-3")));
        assert_eq!(rem("7.5", "2"), Some(d("1.5")));
        assert_eq!(rem("-0.5", "2"), Some(d("1.5")));
        assert_eq!(rem("1", "0"), None);
    }

    #[test]
    fn rounding_to_whole_numbers() {
        use super::Rounding::*;
        for (x, floor, ceil, round) in [
            ("1.5", "1", "2", "2"),
            ("-1.5", "-2", "-1", "-2"),
            ("2.4", "2", "3", "2"),
            ("-2.4", "-3", "-2", "-2"),
            ("3", "3", "3", "3"),
        ] {
            assert_eq!(d(x).round_whole(Floor), Some(d(floor)), "floor {x}");
            assert_eq!(d(x).round_whole(Ceil), Some(d(ceil)), "ceil {x}");
            assert_eq!(
                d(x).round_whole(HalfAwayFromZero),
                Some(d(round)),
                "round {x}"
            );
        }
    }

    #[test]
    fn whole_division_uses_the_exact_quotient() {
        use super::Rounding::*;
        // 0.9999 would round to 1.000 at 3 decimal places.
        assert_eq!(d("9999").div_whole(d("10000"), Floor), Some(d("0")));
        assert_eq!(d("9999").checked_div(d("10000")), Some(d("1")));
        // A fifth edition game's ability modifiers: (score - 10) / 2, rounded down.
        assert_eq!(d("-1").div_whole(d("2"), Floor), Some(d("-1")));
        assert_eq!(d("7").div_whole(d("2"), Floor), Some(d("3")));
        assert_eq!(d("3").div_whole(d("2"), Ceil), Some(d("2")));
        assert_eq!(d("-5").div_whole(d("2"), HalfAwayFromZero), Some(d("-3")));
        assert_eq!(d("1").div_whole(d("0"), Floor), None);
    }

    #[test]
    fn comparison_and_whole_numbers() {
        assert!(d("40.1") > d("40"));
        assert!(d("-1") < d("0.001"));
        assert_eq!(d("23").to_int(), Some(23));
        assert_eq!(d("23.5").to_int(), None);
    }

    #[test]
    fn stored_as_text_and_reads_whole_numbers() {
        assert_eq!(serde_json::to_string(&d("40.1")).unwrap(), "\"40.1\"");
        assert_eq!(
            serde_json::from_str::<Decimal>("\"40.1\"").unwrap(),
            d("40.1")
        );
        assert_eq!(serde_json::from_str::<Decimal>("3").unwrap(), d("3"));
    }
}
