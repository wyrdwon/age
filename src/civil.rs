//! Proleptic Gregorian calendar arithmetic on integers, with no zone.
//!
//! Needed because a birth record is a *wall-clock reading*, which we must hold
//! as an exact value before any zone rule is applied (docs/decisions/0003).
//! The day-count algorithms are Howard Hinnant's public-domain `days_from_civil`
//! and `civil_from_days`; they are exact for all years and verified below
//! against known dates.

use crate::time::NS_PER_S;
use std::fmt;

pub const NS_PER_DAY: i128 = 86_400 * NS_PER_S;

/// Days since 1970-01-01 for a proleptic Gregorian date.
pub const fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = y - era * 400; // [0, 399]
    let mp = (m as i64 + 9) % 12; // March = 0
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inverse of [`days_from_civil`].
pub const fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub const fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub const fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
    }
}

/// A wall-clock reading as nanoseconds since 1970-01-01T00:00:00 *on the
/// clock face*, with no zone attached. Not an instant: the same `Naive` names
/// different instants in different zones, or none, or two.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Naive(i128);

impl Naive {
    pub const fn from_nanos(ns: i128) -> Self {
        Naive(ns)
    }
    pub const fn nanos(self) -> i128 {
        self.0
    }
    /// Fields must already be valid (the parser checks them).
    pub const fn from_fields(y: i64, mo: u32, d: u32, h: u32, mi: u32, s: u32, ns: u32) -> Self {
        let secs = days_from_civil(y, mo, d) as i128 * 86_400 + (h * 3600 + mi * 60 + s) as i128;
        Naive(secs * NS_PER_S + ns as i128)
    }
    pub const fn plus_nanos(self, ns: i128) -> Naive {
        Naive(self.0 + ns)
    }
    /// (year, month, day, hour, minute, second, nanosecond)
    pub fn fields(self) -> (i64, u32, u32, u32, u32, u32, u32) {
        let days = self.0.div_euclid(NS_PER_DAY) as i64;
        let rem = self.0.rem_euclid(NS_PER_DAY);
        let (y, m, d) = civil_from_days(days);
        let secs = (rem / NS_PER_S) as u32;
        let ns = (rem % NS_PER_S) as u32;
        (y, m, d, secs / 3600, secs / 60 % 60, secs % 60, ns)
    }
}

impl fmt::Display for Naive {
    /// `YYYY-MM-DDTHH:MM:SS[.fraction]`, trailing zeros of the fraction trimmed.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (y, mo, d, h, mi, s, ns) = self.fields();
        write!(f, "{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}")?;
        if ns != 0 {
            let frac = format!("{ns:09}");
            write!(f, ".{}", frac.trim_end_matches('0'))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_day_counts() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(days_from_civil(1969, 12, 31), -1);
        assert_eq!(days_from_civil(2000, 1, 1), 10_957);
    }

    #[test]
    fn roundtrip_every_day_across_four_centuries() {
        let start = days_from_civil(1600, 1, 1);
        let end = days_from_civil(2400, 12, 31);
        for z in start..=end {
            let (y, m, d) = civil_from_days(z);
            assert_eq!(days_from_civil(y, m, d), z);
            assert!(d >= 1 && d <= days_in_month(y, m));
        }
    }

    #[test]
    fn gregorian_leap_rule() {
        assert!(is_leap_year(2000) && !is_leap_year(1900) && is_leap_year(2024));
        assert_eq!(days_in_month(2100, 2), 28);
    }

    #[test]
    fn naive_display_and_fields_roundtrip() {
        let n = Naive::from_fields(1999, 3, 14, 9, 30, 15, 250_000_000);
        assert_eq!(n.to_string(), "1999-03-14T09:30:15.25");
        assert_eq!(n.fields(), (1999, 3, 14, 9, 30, 15, 250_000_000));
        let before_epoch = Naive::from_nanos(-1);
        assert_eq!(before_epoch.to_string(), "1969-12-31T23:59:59.999999999");
    }
}
