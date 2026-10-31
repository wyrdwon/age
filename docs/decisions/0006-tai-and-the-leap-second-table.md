# 0006. Compute on TAI, with an embedded leap-second table and a validity horizon

**Status:** Accepted **Implemented in:** `src/scale.rs`
(`feat(scale): leap table with expiry`)

## Context

To measure elapsed time we need a uniform scale (ADR 0002). Our inputs and the
system clock arrive as UTC/POSIX labels, which skip leap seconds. There have
been 27 insertions since 1972, so TAI - UTC went from 10 s to 37 s. A naive
`now - birth` for someone born in 2000 is about 5 s short (`scale.rs` has a test
for this exact claim).

Where do we get the table? Three real options exist, each with a trap: the
**OS** (`CLOCK_TAI`: only correct if something set the kernel's TAI offset,
which often nothing has), a **host file** (`leap-seconds.list`: may be missing
or past its expiry), or a **built-in table**.

## Decision

- Internal scale is **TAI**. UTC/POSIX labels are converted with the table, then
  subtracted as `Tai - Tai` (ADR 0002).
- The table is **embedded** in `scale.rs` (28 rows, the initial 10 s offset plus
  27 insertions) and sourced from IERS Bulletin C.
- It carries a **validity horizon** (`HORIZON`): the date up to which the table
  is known complete. Past it, results are still computed but flagged
  "unverified: a leap second may be missing, shifting the age by 1 s". IERS
  announces each leap-second decision roughly six months ahead, so the horizon
  is always within about a year of the last bulletin.
- Instants before 1972-01-01 are **rejected**. Before then UTC used fractional
  "rubber" seconds and frequency offsets; the label alone does not determine
  elapsed SI seconds without a historical model of those offsets.
- Read `CLOCK_REALTIME` for "now" and apply *our* table. Never rely on
  `CLOCK_TAI`.

## Alternatives considered

- **`CLOCK_TAI`:** correct only when the kernel's TAI offset was set (by chrony
  or ntpd). On a fresh boot or minimal system it silently equals UTC.
  Unverifiable from inside the program, so we do not trust it.
- **Read the host's `leap-seconds.list`:** keeps up without a rebuild, but the
  file's presence, location and freshness vary. Reasonable future addition (read
  it if present *and* newer), but the embedded table must remain the floor so
  the program never depends on it.
- **A crate (`hifitime`, `chrono`):** both carry a table; neither lets us attach
  the horizon policy we want, and the table is small enough to audit by eye.
- **Smear leap seconds (as some cloud clocks do):** hides the step by stretching
  seconds over hours; the result is not SI seconds. If the host clock is smeared
  our answer is off by up to 0.5 s (see ADR 0009).

## Consequences

Results are exact in SI seconds within the horizon. A leap second added after
the horizon requires a one-line table edit and a new `HORIZON`; forgetting
produces a warning, not a silent error.

The 2022 General Conference on Weights and Measures resolved to enlarge the
allowed UT1-UTC difference by 2035, which will effectively stop leap seconds.
The table then stays constant; no code change is needed.

## How this could be wrong

- **Negative leap second:** never happened, but the format already allows it
  (offsets are stored explicitly, not as +1 steps).
- **Transcription error:** a wrong row would shift ages by a second. The table
  is checked against astropy/ERFA by the oracle test (see `tests/oracle/`), and
  `table_is_ordered_and_has_27_unit_steps` checks shape.
- **Leap second label `23:59:60`:** a birth in that exact second cannot be
  expressed (POSIX has no number for it); the parser rejects `:60` and tells the
  user how to write it instead.

## Try to break it

```
cargo test scale::
uv run tests/oracle/gen.py && cargo test --test oracle   # compare against ERFA
```
Edit one row of `TABLE`; the oracle test must fail.
