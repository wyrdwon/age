//! Parse a birth string into a *civil interval* plus a zone spec
//! (docs/decisions/0003, 0004).
//!
//! Grammar (ISO 8601 partial timestamp, then bracketed annotations, in the
//! spirit of RFC 9557):
//!
//! ```text
//! birth   = partial [ "/" partial ] "[" zone "]" [ "[x-round=" mode "]" ]
//! partial = YYYY [ "-MM" [ "-DD" [ "THH" [ ":MM" [ ":SS" [ "." 1-6 digits ] ] ] ] ] ]
//! zone    = IANA-name | "+HH:MM" | "-HH:MM" | "Z" | "unknown"
//! mode    = "nearest" | "floor"
//! ```
//!
//! The *finest field present* is the granularity. What it means depends on the
//! rounding mode:
//! * `floor`   : the record labels a span; the true time is in `[t, t+g)`.
//!   (A date "1999-03-14" names that whole day.) Default for day or coarser.
//! * `nearest` : the record was rounded; the true time is in `[t-g/2, t+g/2)`.
//!   Default for sub-day granularity. Not defined for day or coarser, because
//!   months and years have no single width to halve.
//!
//! The interval is built on the *wall clock* and is not yet an instant: the zone
//! rules are applied afterwards (zone.rs). Rounding acts on the whole
//! timestamp, so "T00" nearest-hour spans 23:30 to 00:30 and may reach the
//! previous date.

use crate::civil::{days_in_month, Naive, NS_PER_DAY};
use crate::error::{Error, Result};
use crate::time::NS_PER_S;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Granularity {
    Year,
    Month,
    Day,
    Hour,
    Minute,
    Second,
    /// Fractional seconds with this many digits (1 to 6).
    Fraction(u8),
}

impl Granularity {
    pub fn is_sub_day(self) -> bool {
        !matches!(self, Granularity::Year | Granularity::Month | Granularity::Day)
    }
    /// Width in ns for fixed-width granularities (None for calendar units).
    fn fixed_width_ns(self) -> Option<i128> {
        match self {
            Granularity::Hour => Some(3600 * NS_PER_S),
            Granularity::Minute => Some(60 * NS_PER_S),
            Granularity::Second => Some(NS_PER_S),
            Granularity::Fraction(n) => Some(10i128.pow(9 - n as u32)),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Rounding {
    Nearest,
    Floor,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ZoneSpec {
    /// An IANA name, e.g. "Europe/Helsinki" (validated when resolved).
    Named(String),
    /// A fixed offset from UTC, in seconds east.
    Offset(i32),
    /// The zone is not known: bounds only, no distribution.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Birth {
    /// The input, echoed verbatim in reports.
    pub raw: String,
    /// Civil (wall-clock) interval `[lo, hi)`.
    pub lo: Naive,
    pub hi: Naive,
    pub rounding: Rounding,
    pub rounding_explicit: bool,
    pub zone: ZoneSpec,
    /// Finest granularity present in the string.
    pub granularity: Granularity,
}

struct Partial {
    year: i64,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    frac_ns: u32,
    gran: Granularity,
}

struct Cursor<'a> {
    s: &'a str,
    i: usize,
}

impl<'a> Cursor<'a> {
    fn eat(&mut self, c: u8) -> bool {
        if self.s.as_bytes().get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn digits(&mut self, n: usize) -> Result<u32> {
        let end = self.i + n;
        let part = self.s.get(self.i..end).filter(|p| p.bytes().all(|b| b.is_ascii_digit()));
        let part = part.ok_or_else(|| {
            Error::new(format!("expected {n} digits at position {} of '{}'", self.i, self.s))
        })?;
        self.i = end;
        Ok(part.parse().expect("ascii digits"))
    }
}

fn parse_partial(s: &str) -> Result<Partial> {
    let mut c = Cursor { s, i: 0 };
    let mut p = Partial {
        year: c.digits(4)? as i64,
        month: 1,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
        frac_ns: 0,
        gran: Granularity::Year,
    };
    // Each stage either adds a finer field or stops; `finish` rejects leftovers.
    'fields: {
        if !c.eat(b'-') {
            break 'fields;
        }
        p.month = c.digits(2)?;
        p.gran = Granularity::Month;
        if !c.eat(b'-') {
            break 'fields;
        }
        p.day = c.digits(2)?;
        p.gran = Granularity::Day;
        if !c.eat(b'T') {
            break 'fields;
        }
        p.hour = c.digits(2)?;
        p.gran = Granularity::Hour;
        if !c.eat(b':') {
            break 'fields;
        }
        p.minute = c.digits(2)?;
        p.gran = Granularity::Minute;
        if !c.eat(b':') {
            break 'fields;
        }
        p.second = c.digits(2)?;
        p.gran = Granularity::Second;
        if !c.eat(b'.') {
            break 'fields;
        }
        let start = c.i;
        while c.s.as_bytes().get(c.i).is_some_and(|b| b.is_ascii_digit()) {
            c.i += 1;
        }
        let n = c.i - start;
        if !(1..=6).contains(&n) {
            return Err(Error::new(format!(
                "fractional seconds must have 1 to 6 digits (got {n}) in '{s}'"
            )));
        }
        let v: u32 = c.s[start..c.i].parse().expect("ascii digits");
        p.frac_ns = v * 10u32.pow(9 - n as u32);
        p.gran = Granularity::Fraction(n as u8);
    }
    if c.i != s.len() {
        let rest = &s[c.i..];
        let hint = if rest.starts_with(['+', '-', 'Z']) {
            " (put the zone in brackets, e.g. [Europe/Helsinki] or [+02:00], not after the time)"
        } else {
            ""
        };
        return Err(Error::new(format!("unexpected '{rest}' in '{s}'{hint}")));
    }
    validate(&p, s)?;
    Ok(p)
}

fn validate(p: &Partial, s: &str) -> Result<()> {
    let bad = |what: &str| Err(Error::new(format!("{what} out of range in '{s}'")));
    if !(1..=12).contains(&p.month) {
        return bad("month");
    }
    if p.day < 1 || p.day > days_in_month(p.year, p.month) {
        return bad("day");
    }
    if p.hour > 23 {
        return bad("hour");
    }
    if p.minute > 59 {
        return bad("minute");
    }
    if p.second > 59 {
        return Err(Error::new(format!(
            "second out of range in '{s}' (a leap-second label ':60' has no POSIX number; \
             use ':59.9' with a fraction instead)"
        )));
    }
    Ok(())
}

fn parse_zone(z: &str) -> Result<ZoneSpec> {
    if z.eq_ignore_ascii_case("unknown") {
        return Ok(ZoneSpec::Unknown);
    }
    if z == "Z" {
        return Ok(ZoneSpec::Offset(0));
    }
    if let Some(sign) = match z.as_bytes().first() {
        Some(b'+') => Some(1),
        Some(b'-') => Some(-1),
        _ => None,
    } {
        let body = &z[1..];
        let (h, m) = match body.split_once(':') {
            Some((h, m)) => (h, m),
            None if body.len() == 4 => body.split_at(2),
            None if body.len() == 2 => (body, "00"),
            None => return Err(Error::new(format!("bad offset '[{z}]': use +HH:MM"))),
        };
        let (h, m): (i32, i32) = (
            h.parse().map_err(|_| Error::new(format!("bad offset '[{z}]'")))?,
            m.parse().map_err(|_| Error::new(format!("bad offset '[{z}]'")))?,
        );
        if h > 23 || m > 59 {
            return Err(Error::new(format!("offset '[{z}]' out of range")));
        }
        return Ok(ZoneSpec::Offset(sign * (h * 3600 + m * 60)));
    }
    if z.is_empty() {
        return Err(Error::new("empty zone '[]'"));
    }
    Ok(ZoneSpec::Named(z.to_string()))
}

/// Civil interval of one partial under a rounding mode.
fn interval(p: &Partial, mode: Rounding) -> Result<(Naive, Naive)> {
    let t = Naive::from_fields(p.year, p.month, p.day, p.hour, p.minute, p.second, p.frac_ns);
    match mode {
        Rounding::Nearest => {
            let g = p.gran.fixed_width_ns().ok_or_else(|| {
                Error::new(
                    "x-round=nearest needs a time of day (hour or finer): a month or year \
                     has no single width to halve; use floor",
                )
            })?;
            Ok((t.plus_nanos(-g / 2), t.plus_nanos(g / 2)))
        }
        Rounding::Floor => {
            let hi = match p.gran {
                Granularity::Year => Naive::from_fields(p.year + 1, 1, 1, 0, 0, 0, 0),
                Granularity::Month => {
                    let (y, m) = if p.month == 12 { (p.year + 1, 1) } else { (p.year, p.month + 1) };
                    Naive::from_fields(y, m, 1, 0, 0, 0, 0)
                }
                Granularity::Day => t.plus_nanos(NS_PER_DAY),
                g => t.plus_nanos(g.fixed_width_ns().expect("fixed-width")),
            };
            Ok((t, hi))
        }
    }
}

pub fn parse(raw: &str) -> Result<Birth> {
    let raw = raw.trim();
    let (body, annotations) = match raw.find('[') {
        Some(i) => raw.split_at(i),
        None => (raw, ""),
    };
    let mut zone = None;
    let mut rounding_flag = None;
    let mut rest = annotations;
    while !rest.is_empty() {
        let inner = rest
            .strip_prefix('[')
            .and_then(|r| r.split_once(']'))
            .ok_or_else(|| Error::new(format!("malformed annotation near '{rest}'")))?;
        let (content, after) = inner;
        if let Some(mode) = content.strip_prefix("x-round=") {
            let m = match mode {
                "nearest" => Rounding::Nearest,
                "floor" => Rounding::Floor,
                _ => return Err(Error::new(format!("x-round must be nearest or floor, got '{mode}'"))),
            };
            if rounding_flag.replace(m).is_some() {
                return Err(Error::new("x-round given twice"));
            }
        } else if content.starts_with("x-") {
            return Err(Error::new(format!("unknown annotation '[{content}]'")));
        } else if zone.replace(parse_zone(content)?).is_some() {
            return Err(Error::new("more than one zone given"));
        }
        rest = after;
    }
    let zone = zone.ok_or_else(|| {
        Error::new(format!(
            "no zone in '{raw}'. A birth time is meaningless without the zone it was recorded in, \
             and the machine's current zone is not a safe guess. Append e.g. [Europe/Helsinki], \
             [+02:00], or [unknown]."
        ))
    })?;

    let (a, b) = match body.split_once('/') {
        Some((a, b)) => (parse_partial(a)?, Some(parse_partial(b)?)),
        None => (parse_partial(body)?, None),
    };
    let default_for = |p: &Partial| if p.gran.is_sub_day() { Rounding::Nearest } else { Rounding::Floor };
    let mode_a = rounding_flag.unwrap_or_else(|| default_for(&a));
    let (lo, mut hi) = interval(&a, mode_a)?;
    let mut finest = a.gran;
    let mut mode = mode_a;
    if let Some(b) = &b {
        let mode_b = rounding_flag.unwrap_or_else(|| default_for(b));
        let (_, hi_b) = interval(b, mode_b)?;
        hi = hi_b;
        if b.gran.is_sub_day() && !a.gran.is_sub_day() {
            finest = b.gran;
        }
        mode = mode_b;
    }
    if lo >= hi {
        return Err(Error::new("range end must be after range start"));
    }
    Ok(Birth {
        raw: raw.to_string(),
        lo,
        hi,
        rounding: mode,
        rounding_explicit: rounding_flag.is_some(),
        zone,
        granularity: finest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(s: &str) -> (String, String) {
        let b = parse(s).unwrap();
        (b.lo.to_string(), b.hi.to_string())
    }

    #[test]
    fn hour_defaults_to_nearest_and_is_centered() {
        let (lo, hi) = span("1999-03-14T09[UTC]");
        assert_eq!((lo.as_str(), hi.as_str()), ("1999-03-14T08:30:00", "1999-03-14T09:30:00"));
    }

    #[test]
    fn nearest_rounding_acts_on_the_whole_timestamp_not_per_field() {
        // Recorded T00: the true time may be on the previous date.
        let (lo, hi) = span("1999-03-14T00[Z]");
        assert_eq!((lo.as_str(), hi.as_str()), ("1999-03-13T23:30:00", "1999-03-14T00:30:00"));
    }

    #[test]
    fn date_defaults_to_floor_and_labels_the_whole_day() {
        let (lo, hi) = span("1999-03-14[Z]");
        assert_eq!((lo.as_str(), hi.as_str()), ("1999-03-14T00:00:00", "1999-03-15T00:00:00"));
    }

    #[test]
    fn floor_can_be_explicit_for_hours() {
        let (lo, hi) = span("1999-03-14T09[Z][x-round=floor]");
        assert_eq!((lo.as_str(), hi.as_str()), ("1999-03-14T09:00:00", "1999-03-14T10:00:00"));
    }

    #[test]
    fn calendar_units_have_calendar_widths() {
        assert_eq!(span("2000[Z]").1, "2001-01-01T00:00:00");
        assert_eq!(span("2000-12[Z]").1, "2001-01-01T00:00:00");
        let b = parse("2000-02[Z]").unwrap();
        assert_eq!((b.lo.to_string(), b.hi.to_string()), ("2000-02-01T00:00:00".into(), "2000-03-01T00:00:00".into()));
        assert_eq!((b.hi.nanos() - b.lo.nanos()) / NS_PER_DAY, 29); // leap February
    }

    #[test]
    fn fractional_seconds_nearest() {
        let (lo, hi) = span("1999-03-14T09:30:15.25[Z]");
        assert_eq!(lo, "1999-03-14T09:30:15.245");
        assert_eq!(hi, "1999-03-14T09:30:15.255");
    }

    #[test]
    fn range_spans_from_start_of_first_to_end_of_second() {
        let (lo, hi) = span("1999-03-14T06/1999-03-14T12[Z]");
        assert_eq!((lo.as_str(), hi.as_str()), ("1999-03-14T05:30:00", "1999-03-14T12:30:00"));
    }

    #[test]
    fn zones_parse() {
        assert_eq!(parse("2000[Europe/Helsinki]").unwrap().zone, ZoneSpec::Named("Europe/Helsinki".into()));
        assert_eq!(parse("2000[+05:30]").unwrap().zone, ZoneSpec::Offset(19_800));
        assert_eq!(parse("2000[-0800]").unwrap().zone, ZoneSpec::Offset(-28_800));
        assert_eq!(parse("2000[Z]").unwrap().zone, ZoneSpec::Offset(0));
        assert_eq!(parse("2000[unknown]").unwrap().zone, ZoneSpec::Unknown);
    }

    #[test]
    fn rejects_bad_input_with_a_reason() {
        let err = |s: &str| parse(s).unwrap_err().to_string();
        assert!(err("1999-03-14T09").contains("no zone"));
        assert!(err("1999-03-14[Z][x-round=nearest]").contains("needs a time of day"));
        assert!(err("1999-13[Z]").contains("month"));
        assert!(err("1999-02-29[Z]").contains("day"));
        assert!(err("1999-03-14T09+02:00[Z]").contains("put the zone in brackets"));
        assert!(err("1999-03-14T09[Z][UTC]").contains("more than one zone"));
        assert!(err("1999[Z][x-foo=1]").contains("unknown annotation"));
        assert!(err("1999-12-31T23:59:60[Z]").contains("leap-second"));
        assert!(err("1999-03-14T09:30:15.1234567[Z]").contains("1 to 6 digits"));
        assert!(err("1999-03-14T12/1999-03-14T06[Z]").contains("after"));
        assert!(err("[Z]").contains("digits"));
    }
}
