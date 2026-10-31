//! "A year" is not one quantity, so the report is a vector of labelled
//! definitions (docs/decisions/0007).
//!
//! Two kinds, kept apart so the reader knows what is a convention and what is a
//! measurement:
//!
//! * **Exact**: defined as a whole number of SI seconds. No uncertainty in the
//!   unit; the Gregorian and Julian years are rules, not measurements.
//! * **Empirical**: measured astronomical periods. Each carries its value at a
//!   stated epoch, an optional linear drift, and its provenance. The unit
//!   itself has an uncertainty far below our birth uncertainty, so it is
//!   reported but not propagated.
//!
//! All "days" here are 86 400 SI seconds (ephemeris/TT days), not rotations of
//! the Earth: that is how the published values are expressed.

use crate::error::{Error, Result};
use crate::time::{Duration, Posix, NS_PER_S};

const DAY_S: f64 = 86_400.0;
/// J2000.0 = 2000-01-01T12:00 (TT). In POSIX seconds, ignoring the ~64 s
/// TT/UTC offset, which is irrelevant for a drift of -0.5 s per century.
const J2000_POSIX_S: f64 = 946_728_000.0;
const SECONDS_PER_JULIAN_CENTURY: f64 = 36_525.0 * DAY_S;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Exact,
    Empirical,
}

#[derive(Copy, Clone, Debug)]
pub struct Definition {
    pub id: &'static str,
    pub name: &'static str,
    /// What the age is counted in: "years" or "days".
    pub unit: &'static str,
    pub kind: Kind,
    /// Length in days at the reference epoch (exact for `Kind::Exact`).
    pub days: f64,
    /// Linear drift in days per Julian century (0 if constant or negligible).
    pub drift_days_per_century: f64,
    /// Printed next to the value so the definition travels with the number.
    pub provenance: &'static str,
}

pub const GREGORIAN: Definition = Definition {
    id: "gregorian",
    name: "Gregorian year",
    unit: "years",
    kind: Kind::Exact,
    days: 365.2425, // 146097 days / 400 years = 365.2425 exactly
    drift_days_per_century: 0.0,
    provenance: "exact: calendar rule, 146097 d per 400 y",
};
pub const JULIAN: Definition = Definition {
    id: "julian",
    name: "Julian year",
    unit: "years",
    kind: Kind::Exact,
    days: 365.25,
    drift_days_per_century: 0.0,
    provenance: "exact: 365.25 d by convention (IAU)",
};
pub const TROPICAL: Definition = Definition {
    id: "tropical",
    name: "tropical year",
    unit: "years",
    kind: Kind::Empirical,
    days: 365.242_189_669_8,
    drift_days_per_century: -6.153_59e-6,
    provenance: "mean, equinox to equinox; 365.2421896698 d at J2000, -0.0000061536 d/century \
                 (Laskar-style polynomial as tabulated in the Astronomical Almanac / Wikipedia)",
};
pub const SIDEREAL: Definition = Definition {
    id: "sidereal",
    name: "sidereal year",
    unit: "years",
    kind: Kind::Empirical,
    days: 365.256_363_004,
    drift_days_per_century: 0.0,
    provenance: "Earth's orbit relative to the stars; 365.256363004 d at J2000 (IERS)",
};
pub const ANOMALISTIC: Definition = Definition {
    id: "anomalistic",
    name: "anomalistic year",
    unit: "years",
    kind: Kind::Empirical,
    days: 365.259_636,
    drift_days_per_century: 0.0,
    provenance: "perihelion to perihelion; 365.259636 d (Astronomical Almanac value)",
};
pub const SI_DAY: Definition = Definition {
    id: "si-day",
    name: "SI day",
    unit: "days",
    kind: Kind::Exact,
    days: 1.0,
    drift_days_per_century: 0.0,
    provenance: "exact: 86400 SI s. The mean solar day (UT1) differs by about a millisecond",
};

pub const ALL: [&Definition; 6] = [&GREGORIAN, &JULIAN, &TROPICAL, &SIDEREAL, &ANOMALISTIC, &SI_DAY];
pub const DEFAULT: [&Definition; 4] = [&GREGORIAN, &JULIAN, &TROPICAL, &SIDEREAL];

impl Definition {
    /// Length of the unit in SI seconds, evaluated at epoch `at` (only matters
    /// for definitions with drift; callers pass the middle of the elapsed span).
    pub fn length_seconds(&self, at: Posix) -> f64 {
        let t_cent = (at.nanos() as f64 / NS_PER_S as f64 - J2000_POSIX_S) / SECONDS_PER_JULIAN_CENTURY;
        (self.days + self.drift_days_per_century * t_cent) * DAY_S
    }
    pub fn count(&self, age: Duration, at: Posix) -> f64 {
        age.as_secs_f64() / self.length_seconds(at)
    }
    pub fn is_year(&self) -> bool {
        self.unit == "years"
    }
}

/// How far apart two year definitions place the *same anniversary*, in seconds:
/// the number of years elapsed times the difference in year length.
/// Symmetric in its arguments (uses the mean length for the count).
pub fn anniversary_gap_seconds(age: Duration, a: f64, b: f64) -> f64 {
    age.as_secs_f64() / ((a + b) / 2.0) * (a - b).abs()
}

/// Parse `--measures`: `all`, `default`, or a comma-separated list of ids.
pub fn select(spec: &str) -> Result<Vec<&'static Definition>> {
    match spec {
        "default" => Ok(DEFAULT.to_vec()),
        "all" => Ok(ALL.to_vec()),
        list => list
            .split(',')
            .map(|id| {
                ALL.iter().copied().find(|d| d.id == id.trim()).ok_or_else(|| {
                    let ids: Vec<_> = ALL.iter().map(|d| d.id).collect();
                    Error::new(format!("unknown measure '{id}'; choose from: {}, or 'all'", ids.join(", ")))
                })
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_2020() -> Posix {
        Posix::from_nanos(1_577_836_800 * NS_PER_S as i128)
    }

    #[test]
    fn gregorian_and_julian_are_whole_seconds() {
        assert_eq!(GREGORIAN.length_seconds(at_2020()), 31_556_952.0);
        assert_eq!(JULIAN.length_seconds(at_2020()), 31_557_600.0);
        assert_eq!(146_097.0 / 400.0, GREGORIAN.days);
    }

    #[test]
    fn tropical_year_is_the_published_value_at_j2000_and_drifts_slowly() {
        let j2000 = Posix::from_nanos(946_728_000 * NS_PER_S as i128);
        let l = TROPICAL.length_seconds(j2000);
        assert!((l - 365.242_189_669_8 * 86_400.0).abs() < 1e-6);
        let later = Posix::from_nanos((946_728_000 + 36_525 * 86_400) * NS_PER_S as i128);
        let drift = TROPICAL.length_seconds(later) - l;
        assert!((drift + 0.5316).abs() < 0.001, "about -0.53 s per century, got {drift}");
    }

    #[test]
    fn primer_claim_gregorian_vs_julian_at_age_20() {
        // docs/PRIMER.md: "roughly 13,000 s at age 20".
        let age = Duration::from_secs((20.0 * 31_556_952.0) as i64);
        let gap = anniversary_gap_seconds(age, GREGORIAN.length_seconds(at_2020()), JULIAN.length_seconds(at_2020()));
        assert!((gap - 12_960.0).abs() < 50.0, "got {gap}");
    }

    #[test]
    fn count_in_a_definition() {
        let age = Duration::from_secs(31_556_952 * 10);
        assert!((GREGORIAN.count(age, at_2020()) - 10.0).abs() < 1e-12);
    }

    #[test]
    fn selection() {
        assert_eq!(select("default").unwrap().len(), 4);
        assert_eq!(select("all").unwrap().len(), 6);
        assert_eq!(select("julian, sidereal").unwrap()[1].id, "sidereal");
        assert!(select("lunar").unwrap_err().to_string().contains("choose from"));
    }
}
