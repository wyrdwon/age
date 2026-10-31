//! "Now", and what the machine itself admits about its error
//! (docs/decisions/0009).
//!
//! We read `CLOCK_REALTIME` through `std` and, on Linux, ask the kernel for its
//! own synchronisation state with `adjtimex` in read-only mode (`modes = 0`).
//! The kernel tracks a running *maximum error* bound when an NTP client such as
//! chrony or systemd-timesyncd is disciplining the clock, and sets `STA_UNSYNC`
//! when none is. We report both rather than guess. No network access happens
//! here: the clock term is orders of magnitude below the birth-time term.
//!
//! This is the only module containing `unsafe`.

use crate::error::{Error, Result};
use crate::time::{Duration, Posix, NS_PER_S};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Kernel reports a disciplined clock with this maximum error.
    Synced { max_error: Duration },
    /// Kernel says no time source is disciplining the clock: no bound.
    Unsynced,
    /// Could not ask (non-Linux, or the call was refused): no bound.
    Unknown,
    /// The caller supplied the instant (`--at-posix`); the clock was not read.
    Supplied,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub now: Posix,
    pub status: Status,
}

pub fn supplied(now: Posix) -> Reading {
    Reading { now, status: Status::Supplied }
}

pub fn read() -> Result<Reading> {
    let d = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Error::new("system clock is before 1970-01-01: refusing to report an age"))?;
    let now = Posix::from_nanos(d.as_secs() as i128 * NS_PER_S + d.subsec_nanos() as i128);
    Ok(Reading { now, status: kernel_status() })
}

#[cfg(target_os = "linux")]
fn kernel_status() -> Status {
    // SAFETY: `timex` is plain old data, all-zero is a valid value, and
    // `modes == 0` makes adjtimex read-only (it needs no privilege and changes
    // nothing). The pointer is to a live local for the duration of the call.
    let (state, tx) = unsafe {
        let mut tx: libc::timex = std::mem::zeroed();
        (libc::adjtimex(&mut tx), tx)
    };
    if state < 0 {
        Status::Unknown
    } else if state == libc::TIME_ERROR || tx.status & libc::STA_UNSYNC != 0 {
        Status::Unsynced
    } else {
        // `maxerror` is in microseconds.
        Status::Synced { max_error: Duration::from_nanos(tx.maxerror as i128 * 1_000) }
    }
}

#[cfg(not(target_os = "linux"))]
fn kernel_status() -> Status {
    Status::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supplied_instants_are_passed_through() {
        let r = supplied(Posix::from_nanos(42));
        assert_eq!((r.now.nanos(), r.status), (42, Status::Supplied));
    }

    #[test]
    fn reading_is_plausible_and_status_is_one_of_the_honest_cases() {
        let r = read().unwrap();
        // 2020-01-01 as a lower bound: catches a zeroed or garbage clock read.
        assert!(r.now.nanos() > 1_577_836_800 * NS_PER_S);
        assert!(matches!(
            r.status,
            Status::Synced { .. } | Status::Unsynced | Status::Unknown
        ));
        if let Status::Synced { max_error } = r.status {
            assert!(max_error.as_nanos() >= 0);
        }
    }
}
