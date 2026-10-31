//! Leap-second table and the POSIX-label to TAI conversion
//! (docs/decisions/0006).
//!
//! UTC = TAI - (whole seconds). The whole-second offset changes only when a
//! leap second is inserted at the end of 30 June or 31 December. POSIX time
//! hides those steps, so to measure elapsed time we convert labels to TAI by
//! adding the offset in force at that label, then subtract in TAI.
//!
//! The table is embedded (about 30 lines) rather than read from the host so the
//! answer does not depend on a file that may be missing or stale. In exchange
//! it carries a **validity horizon**: past it, we still compute but flag the
//! result, because a leap second may have been announced that we do not know.

use crate::civil::days_from_civil;
use crate::error::{Error, Result};
use crate::time::{Posix, Tai, NS_PER_S};

/// (year, month, day, TAI - UTC in seconds from 00:00:00 UTC of that date).
/// Offset 10 s at 1972-01-01 is the initial value of the integer-second era;
/// each later row is one inserted leap second (27 of them).
pub const TABLE: [(i64, u32, u32, i64); 28] = [
    (1972, 1, 1, 10),
    (1972, 7, 1, 11),
    (1973, 1, 1, 12),
    (1974, 1, 1, 13),
    (1975, 1, 1, 14),
    (1976, 1, 1, 15),
    (1977, 1, 1, 16),
    (1978, 1, 1, 17),
    (1979, 1, 1, 18),
    (1980, 1, 1, 19),
    (1981, 7, 1, 20),
    (1982, 7, 1, 21),
    (1983, 7, 1, 22),
    (1985, 7, 1, 23),
    (1988, 1, 1, 24),
    (1990, 1, 1, 25),
    (1991, 1, 1, 26),
    (1992, 7, 1, 27),
    (1993, 7, 1, 28),
    (1994, 7, 1, 29),
    (1996, 1, 1, 30),
    (1997, 7, 1, 31),
    (1999, 1, 1, 32),
    (2006, 1, 1, 33),
    (2009, 1, 1, 34),
    (2012, 7, 1, 35),
    (2015, 7, 1, 36),
    (2017, 1, 1, 37),
];

/// The table is known complete for instants before this date (00:00 UTC).
/// Source: IERS Bulletin C 72 (2026-07-06) confirmed no leap second at the end
/// of December 2026; the matching leap-seconds.list expires 2027-06-28.
pub const HORIZON: (i64, u32, u32) = (2027, 6, 28);
pub const SOURCE: &str = "IERS Bulletin C 72 (2026-07-06); valid until 2027-06-28";

fn row_start_s(r: &(i64, u32, u32, i64)) -> i64 {
    days_from_civil(r.0, r.1, r.2) * 86_400
}

pub fn horizon() -> Posix {
    Posix::from_nanos(days_from_civil(HORIZON.0, HORIZON.1, HORIZON.2) as i128 * 86_400 * NS_PER_S)
}

/// True if `p` is at or after the table's validity horizon.
pub fn beyond_horizon(p: Posix) -> bool {
    p >= horizon()
}

/// TAI - UTC in whole seconds at the POSIX label `p`. Errors before 1972.
pub fn tai_minus_utc(p: Posix) -> Result<i64> {
    let secs = p.nanos().div_euclid(NS_PER_S) as i64;
    TABLE
        .iter()
        .rev()
        .find(|r| row_start_s(r) <= secs)
        .map(|r| r.3)
        .ok_or_else(|| {
            Error::new(
                "dates before 1972-01-01 are rejected: UTC then used fractional 'rubber' seconds, \
                 so elapsed SI time cannot be computed from the label without a historical model",
            )
        })
}

pub fn to_tai(p: Posix) -> Result<Tai> {
    Ok(Tai::from_nanos(p.nanos() + tai_minus_utc(p)? as i128 * NS_PER_S))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::civil::Naive;
    use crate::time::Duration;

    fn utc(y: i64, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> Posix {
        Posix::from_nanos(Naive::from_fields(y, mo, d, h, mi, s, 0).nanos())
    }

    #[test]
    fn table_is_ordered_and_has_27_unit_steps() {
        for w in TABLE.windows(2) {
            assert!(row_start_s(&w[0]) < row_start_s(&w[1]), "dates increase");
            assert_eq!(w[1].3 - w[0].3, 1, "each row is exactly one inserted second");
        }
        assert_eq!(TABLE.last().unwrap().3 - TABLE[0].3, 27);
        // Every step is at the end of June or December, as the rules require.
        for r in &TABLE[1..] {
            assert!(r.2 == 1 && (r.1 == 1 || r.1 == 7));
        }
    }

    #[test]
    fn leap_second_is_counted_across_the_2016_boundary() {
        // POSIX says 1 s apart; the Earth says 2 SI seconds (23:59:60 existed).
        let a = to_tai(utc(2016, 12, 31, 23, 59, 59)).unwrap();
        let b = to_tai(utc(2017, 1, 1, 0, 0, 0)).unwrap();
        assert_eq!(b - a, Duration::from_secs(2));
    }

    #[test]
    fn no_step_on_an_ordinary_day() {
        let a = to_tai(utc(2020, 5, 5, 12, 0, 0)).unwrap();
        let b = to_tai(utc(2020, 5, 5, 12, 0, 1)).unwrap();
        assert_eq!(b - a, Duration::from_secs(1));
    }

    #[test]
    fn known_offsets() {
        assert_eq!(tai_minus_utc(utc(1972, 1, 1, 0, 0, 0)).unwrap(), 10);
        assert_eq!(tai_minus_utc(utc(1998, 12, 31, 23, 59, 59)).unwrap(), 31);
        assert_eq!(tai_minus_utc(utc(1999, 1, 1, 0, 0, 0)).unwrap(), 32);
        assert_eq!(tai_minus_utc(utc(2026, 10, 31, 0, 0, 0)).unwrap(), 37);
    }

    #[test]
    fn primer_claim_five_leap_seconds_since_2000() {
        let d = tai_minus_utc(utc(2026, 1, 1, 0, 0, 0)).unwrap() - tai_minus_utc(utc(2000, 1, 1, 0, 0, 0)).unwrap();
        assert_eq!(d, 5);
    }

    #[test]
    fn pre_1972_is_rejected_with_a_reason() {
        let e = to_tai(utc(1971, 12, 31, 23, 59, 59)).unwrap_err();
        assert!(e.to_string().contains("rubber"));
    }

    #[test]
    fn horizon_flag() {
        assert!(!beyond_horizon(utc(2027, 6, 27, 23, 59, 59)));
        assert!(beyond_horizon(utc(2027, 6, 28, 0, 0, 0)));
    }
}
