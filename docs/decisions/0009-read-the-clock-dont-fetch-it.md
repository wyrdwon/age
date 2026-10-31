# 0009. Read the system clock and the kernel's own error bound; do not fetch time

**Status:** Accepted **Implemented in:** `src/clock.rs`
(`feat(clock): adjtimex bound`)

## Context

Is it worth measuring the current time precisely? Compare the error terms for an
hour-rounded birth (`DESIGN.md` section 4):

  | Term | Size |
  | --- | --- |
  | Birth rounding (one standard deviation) | about 1000 s |
  | Unsynchronised consumer clock | milliseconds to a few seconds |
  | NTP-synchronised clock | milliseconds or better |

The clock is a thousand times smaller than the dominant term. Fetching "more
authoritative" time over the network would add latency, a dependency, a failure
mode (no connection) and an attack surface, to improve a term nobody can see. It
only matters if the user supplies a birth to the second; the report must then
say so honestly rather than pretend.

## Decision

- "Now" is `CLOCK_REALTIME` via `std::time::SystemTime`. No network by default.
- On Linux, call `adjtimex` with `modes = 0` (read-only) to obtain the kernel's
  state: **Synced** with a maximum-error bound (microseconds, as maintained by
  the NTP/chrony discipline), **Unsynced** (`STA_UNSYNC` or `TIME_ERROR`), or
  **Unknown** if the call is refused or the platform lacks it.
- The report prints that status. The bound enters the uncertainty budget as a
  uniform half-width (`u = max_error / sqrt(3)`); when unsynced or unknown it
  does not enter the sum, and the report says "unbounded" instead of inventing a
  number.
- A clock before 1970, or an age that comes out negative, is a **hard error**
  (the VM-resume or broken-RTC case).
- `--at-posix <seconds>` supplies the instant instead; the status is then
  `Supplied`. This makes the tool reproducible and testable.
- Opt-in network time (NTS) is a possible future flag; it is a non-goal today
  (ADR 0011).

## Alternatives considered

- **Fetch NTP/NTS at every call:** higher authority, ~100 ms latency, needs a
  network, and the improvement is invisible under a ~1000 s birth term.
- **`CLOCK_TAI`:** see ADR 0006; not trustworthy without knowing who set it.
- **`clock_gettime` via libc:** identical to `SystemTime` on Linux; `std` has no
  `unsafe`.
- **Ignore sync state:** would print a confident answer from a machine whose
  clock may be seconds or minutes off.

## Consequences

The clock term is visible and honest when it is knowable, and explicitly
"unbounded" when not. Birth-term-dominated reports (the normal case) are
unaffected.

## How this could be wrong

- `maxerror` is the kernel's bound, which assumes the time source itself is
  right. A bad NTP server can discipline the clock confidently to the wrong
  time.
- **Leap-second smearing:** some time services stretch seconds around a leap
  second instead of inserting one. A smeared clock differs from true UTC by up
  to 0.5 s around such events, which the kernel does not report.
- Containers and VMs may report the *host's* state or refuse `adjtimex`; the
  `Unknown` branch exists for that.
- A leap second in progress (`TIME_INS`, `TIME_OOP`) is not specially handled; a
  call during the one second in question is ambiguous by 1 s.

## Try to break it

```
age --at-posix 1700000000 <birth>        # status must read "supplied", not "synced"
sudo chronyc makestep; age <birth>       # compare the reported bound with `chronyc tracking`
cargo test clock::
```
