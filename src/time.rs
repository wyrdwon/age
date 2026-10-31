//! Instants and durations as exact integers (docs/decisions/0002).
//!
//! Three types, deliberately not interchangeable:
//!
//! * [`Duration`]: a length of SI time.
//! * [`Tai`]: a point on the uniform atomic scale. Subtracting two gives a
//!   [`Duration`]; this is the only way to measure elapsed time in this crate.
//! * [`Posix`]: a *label* from the POSIX/UTC world, which pretends every day
//!   has 86 400 s. It has no `Sub`: the difference of two labels is not an
//!   elapsed time (docs/PRIMER.md section 6). Convert with `scale::to_tai` first.
//!
//! Floats exist only for presentation (`Duration::as_secs_f64`).
//!
//! ```
//! use age::time::{Tai, Duration};
//! let a = Tai::from_nanos(5);
//! let b = Tai::from_nanos(2);
//! assert_eq!(a - b, Duration::from_nanos(3));
//! ```
//!
//! Subtracting labels does not compile (and this block fails if it ever does):
//!
//! ```compile_fail
//! use age::time::Posix;
//! let a = Posix::from_nanos(5);
//! let b = Posix::from_nanos(2);
//! let _ = a - b;
//! ```

use std::ops::{Add, Neg, Sub};

pub const NS_PER_S: i128 = 1_000_000_000;

/// A signed length of SI time in nanoseconds. i128 covers about 5e21 years,
/// so "centuries or millennia" cannot overflow.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Duration(i128);

impl Duration {
    pub const ZERO: Duration = Duration(0);

    pub const fn from_nanos(ns: i128) -> Self {
        Duration(ns)
    }
    pub const fn from_secs(s: i64) -> Self {
        Duration(s as i128 * NS_PER_S)
    }
    pub const fn as_nanos(self) -> i128 {
        self.0
    }
    /// Presentation only. Never feed the result back into instant arithmetic.
    pub fn as_secs_f64(self) -> f64 {
        self.0 as f64 / NS_PER_S as f64
    }
    pub fn abs(self) -> Duration {
        Duration(self.0.abs())
    }
}

impl Add for Duration {
    type Output = Duration;
    fn add(self, o: Duration) -> Duration {
        Duration(self.0 + o.0)
    }
}
impl Sub for Duration {
    type Output = Duration;
    fn sub(self, o: Duration) -> Duration {
        Duration(self.0 - o.0)
    }
}
impl Neg for Duration {
    type Output = Duration;
    fn neg(self) -> Duration {
        Duration(-self.0)
    }
}

/// Nanoseconds on the uniform atomic scale, counted from the instant labelled
/// 1970-01-01T00:00:00 TAI. Only differences are physical.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tai(i128);

impl Tai {
    pub const fn from_nanos(ns: i128) -> Self {
        Tai(ns)
    }
    pub const fn nanos(self) -> i128 {
        self.0
    }
}

impl Sub for Tai {
    type Output = Duration;
    fn sub(self, o: Tai) -> Duration {
        Duration(self.0 - o.0)
    }
}
impl Add<Duration> for Tai {
    type Output = Tai;
    fn add(self, d: Duration) -> Tai {
        Tai(self.0 + d.0)
    }
}
impl Sub<Duration> for Tai {
    type Output = Tai;
    fn sub(self, d: Duration) -> Tai {
        Tai(self.0 - d.0)
    }
}

/// Nanoseconds since 1970-01-01T00:00:00 UTC *as POSIX counts it* (leap
/// seconds have no number of their own). A label, not a measure of time.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Posix(i128);

impl Posix {
    pub const fn from_nanos(ns: i128) -> Self {
        Posix(ns)
    }
    pub const fn nanos(self) -> i128 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_arithmetic_is_exact_beyond_f64_range() {
        // 10^21 ns + 1 ns is not representable in f64 (53-bit mantissa).
        let big = Duration::from_nanos(1_000_000_000_000_000_000_000);
        assert_eq!((big + Duration::from_nanos(1)).as_nanos(), 1_000_000_000_000_000_000_001);
        let f = big.as_nanos() as f64;
        assert_eq!(f + 1.0, f, "f64 cannot see the extra nanosecond");
    }

    #[test]
    fn tai_difference_and_shift_roundtrip() {
        let t = Tai::from_nanos(123);
        let d = Duration::from_secs(7);
        assert_eq!((t + d) - t, d);
        assert_eq!((t + d) - d, t);
    }

    #[test]
    fn f64_would_lose_nanoseconds_at_current_epoch() {
        // The concrete reason for ADR 0002: at ~1.8e9 s, adjacent f64 values
        // are >100 ns apart, so a 1 ns difference vanishes.
        let ns: i128 = 1_800_000_000 * NS_PER_S;
        let as_secs = ns as f64 / 1e9;
        let as_secs_plus_1ns = (ns + 1) as f64 / 1e9;
        assert_eq!(as_secs, as_secs_plus_1ns);
    }
}
