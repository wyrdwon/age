//! Calendar (anniversary-based) age, kept apart from elapsed time
//! (docs/decisions/0008).
//!
//! "27 years, 7 months, 17 days" counts *anniversaries on a wall calendar*. It
//! is an integer-valued, zone-dependent answer, not a duration, so it lives in
//! its own section of the report with its own zone (`--cal-zone`). The
//! arithmetic (month lengths, day clamping) is jiff's; we only decide which
//! instants to feed it and how fine a unit is honest.

use crate::error::{Error, Result};
use crate::time::Posix;
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp, Unit, Zoned, ZonedDifference};

pub struct Summary {
    /// Age at the central birth estimate.
    pub central: Span,
    /// Whole years if the birth interval cannot move an anniversary, else the
    /// two candidates (younger, older).
    pub years: YearsCertainty,
    pub smallest: Unit,
}

#[derive(Debug, PartialEq, Eq)]
pub enum YearsCertainty {
    Certain(i16),
    EitherOf(i16, i16),
}

fn zoned(p: Posix, tz: &TimeZone) -> Result<Zoned> {
    let ts = Timestamp::from_nanosecond(p.nanos()).map_err(|e| Error::new(format!("calendar range: {e}")))?;
    Ok(ts.to_zoned(tz.clone()))
}

/// Full-precision span. We deliberately do not pass `smallest` to jiff: in the
/// version we tested, rounding to Second/Day against a calendar-relative span
/// gave wrong years (e.g. P27Y2DT23H30M where the exact span is P26Y11M30DT23H30M).
/// Truncation is done at display time instead, by not printing finer fields.
fn span_between(birth: Posix, now: Posix, tz: &TimeZone) -> Result<Span> {
    let (b, n) = (zoned(birth, tz)?, zoned(now, tz)?);
    n.since(ZonedDifference::new(&b).largest(Unit::Year))
        .map_err(|e| Error::new(format!("calendar arithmetic: {e}")))
}

/// Finest unit that does not claim more than the uncertainty supports. The
/// uncertainty is written to two significant digits (GUM), so its last digit has
/// place value `p`; we show the smallest unit whose length is at least `p`.
/// Example: u = 1039 s has last place 100 s, so minutes would overstate and the
/// answer stops at hours.
pub fn honest_unit(sigma_seconds: f64) -> Unit {
    let place = if sigma_seconds > 0.0 { 10f64.powi(sigma_seconds.log10().floor() as i32 - 1) } else { 0.0 };
    [(1.0, Unit::Second), (60.0, Unit::Minute), (3_600.0, Unit::Hour)]
        .iter()
        .find(|(len, _)| *len >= place)
        .map(|(_, u)| *u)
        .unwrap_or(Unit::Day)
}

/// `older`/`younger` are the extremes of the birth interval (earliest and
/// latest instant); `central` is the estimate printed.
pub fn summarize(
    older: Posix,
    central: Posix,
    younger: Posix,
    now: Posix,
    tz: &TimeZone,
    smallest: Unit,
) -> Result<Summary> {
    let span = span_between(central, now, tz)?;
    let y_old = span_between(older, now, tz)?.get_years();
    let y_young = span_between(younger, now, tz)?.get_years();
    let years = if y_old == y_young { YearsCertainty::Certain(y_old) } else { YearsCertainty::EitherOf(y_young, y_old) };
    Ok(Summary { central: span, years, smallest })
}

impl Summary {
    pub fn describe(&self) -> String {
        let s = &self.central;
        let mut out = format!("{}y {}m {}d", s.get_years(), s.get_months(), s.get_days());
        match self.smallest {
            Unit::Hour => out += &format!(" {}h", s.get_hours()),
            Unit::Minute => out += &format!(" {}h {}min", s.get_hours(), s.get_minutes()),
            Unit::Second => out += &format!(" {}h {}min {}s", s.get_hours(), s.get_minutes(), s.get_seconds()),
            _ => {}
        }
        out
    }
    pub fn years_line(&self) -> String {
        match self.years {
            YearsCertainty::Certain(y) => format!("{y} years (certain)"),
            YearsCertainty::EitherOf(a, b) => format!("{a} or {b} years (an anniversary falls inside the birth interval)"),
        }
    }
}

pub fn zone_by_name(name: &str) -> Result<TimeZone> {
    TimeZone::get(name).map_err(|e| Error::new(format!("unknown --cal-zone '{name}': {e}")))
}

pub fn system_zone() -> TimeZone {
    TimeZone::system()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::civil::Naive;

    fn utc(y: i64, mo: u32, d: u32, h: u32, mi: u32) -> Posix {
        Posix::from_nanos(Naive::from_fields(y, mo, d, h, mi, 0, 0).nanos())
    }

    #[test]
    fn simple_anniversary_arithmetic() {
        let tz = TimeZone::UTC;
        let b = utc(1999, 3, 14, 0, 0);
        let s = summarize(b, b, b, utc(2026, 10, 31, 12, 0), &tz, Unit::Hour).unwrap();
        assert_eq!(s.describe(), "27y 7m 17d 12h");
        assert_eq!(s.years, YearsCertainty::Certain(27));
    }

    #[test]
    fn straddling_an_anniversary_is_reported_as_either_or() {
        let tz = TimeZone::UTC;
        let (old, young) = (utc(1999, 3, 13, 23, 30), utc(1999, 3, 14, 0, 30));
        let now = utc(2026, 3, 14, 0, 0); // between the two candidate birthdays
        let s = summarize(old, utc(1999, 3, 14, 0, 0), young, now, &tz, Unit::Minute).unwrap();
        assert_eq!(s.years, YearsCertainty::EitherOf(26, 27));
        assert!(s.years_line().contains("26 or 27"));
    }

    #[test]
    fn calendar_age_depends_on_the_observing_zone() {
        // US DST began 4 Apr in 1999 but 8 Mar in 2026, so the same UTC
        // anniversary lands on different wall-clock dates in New York.
        let b = utc(1999, 3, 14, 4, 30);
        let now = utc(2026, 3, 14, 4, 30);
        let ny = summarize(b, b, b, now, &zone_by_name("America/New_York").unwrap(), Unit::Hour).unwrap();
        let utc_age = summarize(b, b, b, now, &TimeZone::UTC, Unit::Hour).unwrap();
        assert_eq!(utc_age.describe(), "27y 0m 0d 0h");
        assert_eq!(ny.describe(), "27y 0m 0d 1h");
    }

    #[test]
    fn honest_unit_is_never_finer_than_the_uncertainty() {
        assert_eq!(honest_unit(1039.0), Unit::Hour); // last place 100 s
        assert_eq!(honest_unit(0.3), Unit::Second);
        assert_eq!(honest_unit(30.0), Unit::Second);
        assert_eq!(honest_unit(500.0), Unit::Minute); // last place 10 s
        assert_eq!(honest_unit(200_000.0), Unit::Day);
    }
}
