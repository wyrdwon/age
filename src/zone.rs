//! Turn a civil (wall-clock) interval into the set of instants it can denote
//! (docs/decisions/0004, 0005).
//!
//! The interval `[lo, hi)` is a set of *readings on a wall clock*. The question
//! "which instants showed a reading in that set?" has an exact answer, the
//! **preimage** of the interval under the zone's `instant -> reading` map. We
//! compute it directly instead of asking a library to pick one instant, because
//! a library must break ties that the data does not break:
//!
//! * **fold** (clocks went back): one reading, two instants, so the preimage has
//!   two pieces and is *wider* than the recorded interval;
//! * **gap** (clocks went forward): some readings never happened, so the
//!   preimage is *narrower* (or empty).
//!
//! Method: within a stretch where the zone's offset `o` is constant,
//! `reading = instant + o`, so the preimage is `[lo - o, hi - o)` clipped to
//! that stretch. We cut the timeline at every transition near the interval,
//! do that per stretch, and merge touching pieces.

use crate::birth::{Birth, ZoneSpec};
use crate::civil::Naive;
use crate::error::{Error, Result};
use crate::time::{Posix, NS_PER_S};
use jiff::tz::TimeZone;
use jiff::Timestamp;

/// How far around the interval we look for transitions. Any instant whose
/// reading lies in `[lo, hi)` is within `max |offset|` of it; the largest
/// offset magnitude in the IANA database is about 15 h 56 min (an old LMT).
const MARGIN_NS: i128 = 20 * 3600 * NS_PER_S;

/// Offsets observed in civil use, for a zone declared `unknown`.
const MIN_OFFSET_S: i128 = -12 * 3600;
const MAX_OFFSET_S: i128 = 14 * 3600;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Model {
    /// Equal likelihood across the pieces (proportional to width).
    Uniform,
    /// Bounds are known but no distribution is justified (unknown zone).
    BoundsOnly,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    /// Disjoint, sorted, half-open `[lo, hi)` pieces of POSIX-labelled instants.
    pub pieces: Vec<(Posix, Posix)>,
    pub model: Model,
    /// Human-readable flags (fold, gap, unknown zone), shown in the report.
    pub notes: Vec<String>,
}

impl Resolved {
    pub fn hull(&self) -> (Posix, Posix) {
        (self.pieces[0].0, self.pieces.last().expect("non-empty").1)
    }
    pub fn total_width_ns(&self) -> i128 {
        self.pieces.iter().map(|(l, h)| h.nanos() - l.nanos()).sum()
    }
}

pub fn resolve(b: &Birth) -> Result<Resolved> {
    resolve_civil(b.lo, b.hi, &b.zone)
}

pub fn resolve_civil(lo: Naive, hi: Naive, zone: &ZoneSpec) -> Result<Resolved> {
    let recorded = hi.nanos() - lo.nanos();
    let mut notes = Vec::new();
    let (pieces, model) = match zone {
        ZoneSpec::Offset(s) => {
            let o = *s as i128 * NS_PER_S;
            (vec![(lo.nanos() - o, hi.nanos() - o)], Model::Uniform)
        }
        ZoneSpec::Unknown => {
            notes.push(format!(
                "zone unknown: spans every offset from -12:00 to +14:00 ({} h wider than recorded); \
                 bounds only, no distribution",
                (MAX_OFFSET_S - MIN_OFFSET_S) / 3600
            ));
            let l = lo.nanos() - MAX_OFFSET_S * NS_PER_S;
            let h = hi.nanos() - MIN_OFFSET_S * NS_PER_S;
            (vec![(l, h)], Model::BoundsOnly)
        }
        ZoneSpec::Named(name) => (named_preimage(lo, hi, name)?, Model::Uniform),
    };
    if pieces.is_empty() {
        return Err(Error::new(format!(
            "the recorded time never occurred in this zone (it falls entirely inside a clock gap, \
             civil {lo} to {hi})"
        )));
    }
    let total: i128 = pieces.iter().map(|(l, h)| h - l).sum();
    let secs = |ns: i128| ns as f64 / NS_PER_S as f64;
    if matches!(zone, ZoneSpec::Named(_)) {
        if total > recorded {
            notes.push(format!(
                "fold: clocks went back inside the recorded interval, so some readings occurred \
                 twice; {} piece(s), total width {} s > recorded {} s",
                pieces.len(),
                secs(total),
                secs(recorded)
            ));
        } else if total < recorded {
            notes.push(format!(
                "gap: clocks went forward inside the recorded interval, so some readings never \
                 occurred; width reduced from {} s to {} s",
                secs(recorded),
                secs(total)
            ));
        }
    }
    Ok(Resolved {
        pieces: pieces.into_iter().map(|(l, h)| (Posix::from_nanos(l), Posix::from_nanos(h))).collect(),
        model,
        notes,
    })
}

fn timestamp(ns: i128) -> Result<Timestamp> {
    Timestamp::from_nanosecond(ns).map_err(|e| Error::new(format!("date out of supported range: {e}")))
}

fn named_preimage(lo: Naive, hi: Naive, name: &str) -> Result<Vec<(i128, i128)>> {
    let tz = TimeZone::get(name).map_err(|e| {
        Error::new(format!(
            "unknown timezone '{name}' ({e}). Use an IANA name like Europe/Helsinki, a fixed \
             offset like [+02:00], or [unknown]. If the name is valid, the host tz database may \
             be missing or old."
        ))
    })?;
    // Cut the window at every transition; the offset is constant between cuts.
    let (w_lo, w_hi) = (lo.nanos() - MARGIN_NS, hi.nanos() + MARGIN_NS);
    let mut cuts = vec![w_lo];
    for tr in tz.following(timestamp(w_lo)?) {
        let t = tr.timestamp().as_nanosecond();
        if t >= w_hi {
            break;
        }
        cuts.push(t);
    }
    cuts.push(w_hi);

    let mut pieces: Vec<(i128, i128)> = Vec::new();
    for w in cuts.windows(2) {
        let (start, end) = (w[0], w[1]);
        let off = tz.to_offset(timestamp(start)?).seconds() as i128 * NS_PER_S;
        let (pl, ph) = ((lo.nanos() - off).max(start), (hi.nanos() - off).min(end));
        if pl >= ph {
            continue;
        }
        match pieces.last_mut() {
            Some(last) if pl <= last.1 => last.1 = last.1.max(ph),
            _ => pieces.push((pl, ph)),
        }
    }
    Ok(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::birth;

    /// POSIX label for a UTC wall-clock reading, for readable expectations.
    fn utc(y: i64, mo: u32, d: u32, h: u32, mi: u32) -> i128 {
        Naive::from_fields(y, mo, d, h, mi, 0, 0).nanos()
    }
    fn pieces(s: &str) -> Vec<(i128, i128)> {
        resolve(&birth::parse(s).unwrap()).unwrap().pieces.iter().map(|(l, h)| (l.nanos(), h.nanos())).collect()
    }

    #[test]
    fn fixed_offset_is_a_simple_shift() {
        // 09:00 at +02:00, rounded: 08:30..09:30 local = 06:30..07:30 UTC.
        assert_eq!(pieces("1999-03-14T09[+02:00]"), vec![(utc(1999, 3, 14, 6, 30), utc(1999, 3, 14, 7, 30))]);
    }

    #[test]
    fn named_zone_uses_the_offset_in_force_then() {
        // Helsinki in July is EEST (+03:00); in January EET (+02:00).
        assert_eq!(pieces("2020-07-01T12[Europe/Helsinki]"), vec![(utc(2020, 7, 1, 8, 30), utc(2020, 7, 1, 9, 30))]);
        assert_eq!(pieces("2020-01-01T12[Europe/Helsinki]"), vec![(utc(2020, 1, 1, 9, 30), utc(2020, 1, 1, 10, 30))]);
    }

    #[test]
    fn fold_gives_two_pieces_and_a_wider_total() {
        // Helsinki, 2026-10-25: 04:00 EEST becomes 03:00 EET at 01:00 UTC, so
        // readings 03:00..04:00 happen twice. Recorded T03 = readings [02:30, 03:30).
        let r = resolve(&birth::parse("2026-10-25T03[Europe/Helsinki]").unwrap()).unwrap();
        let got: Vec<_> = r.pieces.iter().map(|(l, h)| (l.nanos(), h.nanos())).collect();
        assert_eq!(
            got,
            vec![
                (utc(2026, 10, 24, 23, 30), utc(2026, 10, 25, 0, 30)),
                (utc(2026, 10, 25, 1, 0), utc(2026, 10, 25, 1, 30)),
            ]
        );
        assert_eq!(r.total_width_ns(), 90 * 60 * NS_PER_S);
        assert!(r.notes.iter().any(|n| n.starts_with("fold")));
    }

    #[test]
    fn gap_shrinks_the_interval() {
        // Helsinki, 2026-03-29: 03:00 EET jumps to 04:00 EEST at 01:00 UTC;
        // readings 03:00..04:00 never happen. Recorded T03 = [02:30, 03:30).
        let r = resolve(&birth::parse("2026-03-29T03[Europe/Helsinki]").unwrap()).unwrap();
        let got: Vec<_> = r.pieces.iter().map(|(l, h)| (l.nanos(), h.nanos())).collect();
        assert_eq!(got, vec![(utc(2026, 3, 29, 0, 30), utc(2026, 3, 29, 1, 0))]);
        assert!(r.notes.iter().any(|n| n.starts_with("gap")));
    }

    #[test]
    fn interval_entirely_inside_a_gap_is_an_error() {
        let b = birth::parse("2026-03-29T03:15:00.5[Europe/Helsinki]").unwrap();
        assert!(resolve(&b).unwrap_err().to_string().contains("never occurred"));
    }

    #[test]
    fn skipped_calendar_day_does_not_exist() {
        // Samoa jumped from 2011-12-29 to 2011-12-31.
        let b = birth::parse("2011-12-30[Pacific/Apia]").unwrap();
        assert!(resolve(&b).is_err());
    }

    #[test]
    fn unknown_zone_widens_by_26_hours_and_has_no_distribution() {
        let r = resolve(&birth::parse("1999-03-14T09[unknown]").unwrap()).unwrap();
        assert_eq!(r.model, Model::BoundsOnly);
        assert_eq!(r.total_width_ns(), (3600 + 26 * 3600) * NS_PER_S);
    }

    #[test]
    fn bad_zone_name_is_a_clear_error() {
        let b = birth::parse("1999[Mars/Olympus_Mons]").unwrap();
        assert!(resolve(&b).unwrap_err().to_string().contains("unknown timezone"));
    }

    /// The defining property of a preimage, checked against the zone database
    /// independently of how `resolve` found the answer: every piece edge maps
    /// into the civil interval from inside, and out of it from just outside.
    #[test]
    fn preimage_property_around_real_transitions() {
        let zones = ["Europe/Helsinki", "America/New_York", "Australia/Lord_Howe", "Pacific/Apia", "Asia/Kolkata"];
        let reading = |tz: &TimeZone, ns: i128| ns + tz.to_offset(timestamp(ns).unwrap()).seconds() as i128 * NS_PER_S;
        let (from, to) = (utc(2000, 1, 1, 0, 0), utc(2030, 1, 1, 0, 0));
        let mut checked = 0;
        for name in zones {
            let tz = TimeZone::get(name).unwrap();
            for tr in tz.following(timestamp(from).unwrap()) {
                let t = tr.timestamp().as_nanosecond();
                if t >= to {
                    break;
                }
                let before = tz.to_offset(timestamp(t - 1).unwrap()).seconds() as i128 * NS_PER_S;
                for delta_min in [-90i128, -30, 0, 30, 90] {
                    for width_min in [60i128, 180] {
                        let lo = Naive::from_nanos(t + before + delta_min * 60 * NS_PER_S);
                        let hi = lo.plus_nanos(width_min * 60 * NS_PER_S);
                        let Ok(r) = resolve_civil(lo, hi, &ZoneSpec::Named(name.into())) else { continue };
                        for (pl, ph) in &r.pieces {
                            let (pl, ph) = (pl.nanos(), ph.nanos());
                            let inside = |x: i128| (lo.nanos()..hi.nanos()).contains(&reading(&tz, x));
                            assert!(inside(pl) && inside(ph - 1), "{name} inside edges");
                            assert!(!inside(pl - 1) && !inside(ph), "{name} outside edges");
                            checked += 1;
                        }
                    }
                }
            }
        }
        assert!(checked > 1000, "property test should exercise many cases, did {checked}");
    }
}
