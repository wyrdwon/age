# 0003. A birth is an interval with a stated distribution, not a point

**Status:** Accepted **Implemented in:** `src/civil.rs`, `src/birth.rs`
(`feat(birth): partial-ISO parse with zone suffix and rounding mode`)

## Context

You know your birth time "to within the hour, rounded". Two questions follow:
what does that *mean* as mathematics, and how do we support inputs of different
precision (a bare year, a date, a minute, a fraction of a second) without a
special case per precision?

"Rounded to the hour" means the recorded value `H` stands for any true time in
`[H - 30 min, H + 30 min)`. A *truncated* record would instead mean
`[H, H + 1 h)`. These are different intervals and give different answers, so the
tool must be told which.

## Decision

1. The birth is a **half-open civil interval** `[lo, hi)` built from the *finest
   field present*. Granularity is derived from the string, never special-cased.
2. Two modes, stored with the datum and echoed in every report:
   - `nearest` (record was rounded): `[t - g/2, t + g/2)`. Default for hour or
     finer.
   - `floor` (record labels a span): `[t, t + g)`. Default for day or coarser,
     because "1999-03-14" names a day; nobody rounded anything.
   - `nearest` is **rejected** for day/month/year: they have no single width to
     halve.
3. **Rounding acts on the whole timestamp**, not per field. `T00` nearest-hour
   is `23:30` of the previous date to `00:30`.
4. Within the interval the model is **uniform** (equal likelihood). A uniform
   distribution on half-width `a` has variance `a^2/3` (integrate `x^2/(2a)`
   from `-a` to `a`), so standard uncertainty `u = a/sqrt(3)`; for `a = 1800 s`,
   `u = 1039 s`. Uniform is the maximum-entropy choice given only bounds: it
   asserts nothing beyond the bounds.
5. `start/end` is allowed for a vague phase ("06 to 12 on that day"):
   `[lo(start), hi(end))`.
6. The **zone is mandatory** and written inside the string (ADR 0004).
7. Input rejected rather than guessed: out-of-range fields, `:60` leap-second
   labels (POSIX cannot number them, ADR 0002), more than 6 fractional digits
   (sub-microsecond births are not a real use, and halving 1 ns is not an
   integer).

## Alternatives considered

- **A point plus a single "precision" number:** loses the mode (rounded vs
  truncated), and cannot express a range or calendar-unit widths.
- **Per-field rounding:** wrong at boundaries (`T00` above).
- **Always `nearest` or always `floor`:** one of the two is wrong for any given
  input class; the user told us hours are rounded, and dates are labels.
- **Triangular or normal distribution:** would claim knowledge about where in
  the hour the birth fell. We have none.
- **Using jiff's parser:** it parses full timestamps, not partial ones, and the
  behaviour we need (granularity-derived intervals) is the point of this module.

## Consequences

One code path serves every precision. The report can state its assumptions
verbatim. The interval is still on the *wall clock*; turning it into instants is
ADR 0005.

## How this could be wrong

- The record may have been truncated, or rounded by a human habit (e.g. toward
  the half hour). The tool cannot detect this; that is why `x-round` is
  explicit.
- A rough human memory has fatter tails than uniform; the bounds would then be
  too confident.
- "Birth" itself (first breath, delivery of the head, cord cut) differs by
  minutes. This is **not modelled**; it is listed in `DESIGN.md` section 4.

## Try to break it

`cargo test birth::` shows each case. Then think of a recorded time and ask: "is
the interval I would draw by hand the same?" If not, the mode default is wrong
for that class of input and this ADR should be superseded.
