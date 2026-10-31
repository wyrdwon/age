# 0007. No headline "years": report a labelled vector of year definitions

**Status:** Accepted **Implemented in:** `src/measures.rs`
(`feat(measures): year-definition table with provenance`)

## Context

"27.6 years" sounds precise and is not well defined. At least four lengths of
"year" are in serious use (`docs/PRIMER.md` section 8). The choice is not
cosmetic: Gregorian (365.2425 d) versus Julian (365.25 d) differ by 0.0075 d
(648 s) *per year*, so at age 20 they place an anniversary about 13,000 s apart.
That is roughly seven times the half-width of an hour-rounded birth (1800 s).
The definitional spread is therefore larger than the measurement error, which
means picking one and printing it would be the dominant error in the report,
hidden.

## Decision

- No single "age in years". The report lists a **vector**: each definition with
  its value, its uncertainty, and its length printed next to it.
- Definitions are two kinds, labelled: **exact** (Gregorian, Julian, SI day:
  whole numbers of SI seconds by rule) and **empirical** (tropical, sidereal,
  anomalistic: measurements, with epoch and provenance).
- Default view: Gregorian, Julian, tropical, sidereal. `--measures all` adds the
  anomalistic year and the SI day; `--measures a,b` selects.
- For every pair in the selection, print the **anniversary gap** in seconds:
  `(years elapsed) x |L1 - L2|`, the amount by which the two definitions
  disagree about when "the Nth birthday" falls. Flag it **resolvable** if it
  exceeds three standard uncertainties of the age, i.e. the tool *can* tell the
  definitions apart at this birth precision.
- The tropical year's slow drift (about -0.53 s per century) is evaluated at the
  midpoint of the elapsed span; others are constants.
- Empirical definitions' own uncertainty (far below 1 s per year) is *not*
  propagated; it is orders of magnitude under the birth term.

## Alternatives considered

- **Pick Gregorian** ("it's the civil one"): defensible for calendars, but
  presents a convention as a physical fact.
- **Pick tropical** ("it's the physical one"): also ambiguous, see below.
- **One year definition per flag:** loses the comparison, which is the
  interesting content.
- **Only calendar (anniversary) age:** exact and familiar, but it is an integer
  count, not a duration; both are provided (ADR 0008).

## Consequences

The default output is longer than one line. The gain: the reader can see which
definitional choice matters and which does not at their precision, rather than
trusting an unstated one.

## How this could be wrong

- **"The tropical year" is itself several things.** The mean tropical year is
  365.24219 d, but the interval between successive March equinoxes is about
  365.24237 d and between September equinoxes 365.24202 d: a 31 s per year
  spread, around 14 minutes at age 27, which is *comparable* to our birth
  uncertainty. We use the mean and say so; a user who means "equinox to equinox"
  would get a different number.
- **Provenance is secondary.** Values were cross-checked against published
  tabulations (IERS conventions as quoted in reference works), not recomputed
  from an ephemeris. The anomalistic value has no stated epoch in the sources
  consulted. The absolute error of each is far below 1 s per year; confirm
  before leaning on more than six digits.
- The 3-sigma "resolvable" threshold is a convention, not a law.

## Try to break it

```
age --measures all <your birth>          # does the ordering match the year lengths?
cargo test measures::                    # includes the "13,000 s at 20 y" claim from the primer
```
Compute `age_seconds / length_seconds` by hand for one definition and compare.
