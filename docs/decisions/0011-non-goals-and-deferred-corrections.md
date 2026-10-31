# 0011. What we deliberately do not do (yet), and what would make us start

**Status:** Accepted **Implemented in:** (absence of code) `src/report.rs`
prints these as "not applied" lines

## Context

An honest tool lists what it ignores. Each item below is smaller than the
dominant error for the stated use (a birth known to the hour), so modelling it
would add complexity without changing any printed digit.

## Decision (each item: size, why deferred, trigger to revisit)

- **UT1 (rotation-based) age.** `|UT1 - UTC| < 0.9 s` by construction of UTC. An
  age in "Earth rotations" needs IERS Earth-orientation data, a moving target
  downloaded from outside. *Trigger:* a birth known to better than ~1 s *and* a
  need for rotation-based days. Until then the report prints the bound.
- **Relativistic time scales (TT, TCG).** TCG runs faster than TT by a fraction
  `L_G = 6.969290134e-10`; over 20 years (6.3e8 s) that is about 0.44 s. Which
  frame an "age" lives in is a *choice*, not an error. *Trigger:* a flag
  `--scale tt|tcg`; `hifitime` becomes attractive then (ADR 0001).
- **Network time (NTP/NTS).** The clock term is orders of magnitude below the
  birth term (ADR 0009). *Trigger:* second-level births plus an unsynced
  machine; add as an opt-in flag, never default.
- **Pre-1972 UTC.** Rubber seconds make the label insufficient (ADR 0006).
  *Trigger:* a need for historic ages; requires a model of the BIPM/USNO
  frequency offsets, an ADR of its own.
- **"Which moment is birth".** First breath vs delivery vs cord cut differ by
  minutes and are not recorded consistently. Not modellable from data we have;
  named in the budget so it is not forgotten.
- **Multiple people / a library of births.** One datum, one default.
- **Machine-readable output.** Add `--json` when a consumer exists.

## Alternatives considered

Implementing all of it now. Rejected: each adds a data source or a frame choice
whose maintenance outweighs a correction nobody can see under a ~1000 s term.

## Consequences

The default report is simple; the extension points are named and each has a
written trigger, so scope creep is a decision, not drift.

## How this could be wrong

If the user later records a birth to the second (some do), the clock and UT1
terms stop being negligible and several non-goals flip at once. The error budget
(`age --budget`) is how that would be noticed: the dominant term would change.

## Try to break it

Run `age --budget` with a birth like `1990-06-15T14:30:15.25[Z]` and
`--at-posix`. If the dominant term is no longer the birth interval, revisit this
ADR.
