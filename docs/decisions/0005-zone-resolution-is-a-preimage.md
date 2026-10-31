# 0005. Resolve a civil interval to instants by computing its preimage exactly

**Status:** Accepted **Implemented in:** `src/zone.rs`
(`feat(zone): resolve civil interval through tzdata (fold/gap handling)`)

## Context

The birth is a set of wall-clock readings (ADR 0003). We need the set of
*instants* that showed those readings. Two real-world features break the naive
map "reading to instant":

- **Fold.** When clocks go back (e.g. Helsinki, 2026-10-25, 04:00 becomes
  03:00), readings 03:00 to 04:00 occur twice.
- **Gap.** When clocks go forward (Helsinki, 2026-03-29, 03:00 becomes 04:00),
  readings 03:00 to 04:00 never occur.

Date libraries resolve this with a *disambiguation policy* (earlier, later, or
"compatible": push gap times forward). A policy picks one answer. But the data
does not pick one; it says "either". Picking silently hides an uncertainty of up
to an hour, the same size as our whole birth window.

## Decision

Compute the exact preimage. Within a stretch where the offset `o` is constant,
`reading = instant + o`, so the preimage is `[lo - o, hi - o)` clipped to that
stretch. Cut the timeline at every transition within 20 h of the interval (the
largest historical offset magnitude is about 16 h), do this per stretch, merge
touching pieces. The result is a sorted list of disjoint pieces.

Consequences are reported as facts: a fold gives two pieces and a total width
*greater* than recorded; a gap gives a total width *less* than recorded; a gap
swallowing the whole interval is an error. The statistics (mean and variance)
are those of "uniform over the union of pieces" (ADR 0010 uses them).

## Alternatives considered

- **jiff's own disambiguation (`compatible`, `earlier`, `later`):** picks one
  instant; loses the fold's second branch and mis-sizes gaps.
- **Hull only (earliest start, latest end):** over-states the uncertainty by
  including the quiet stretch between two fold pieces (e.g. 30 min of "can't
  have been then"). We keep the pieces for the statistics and use the hull only
  for printed bounds.
- **Resolve the two endpoints and subtract:** wrong when a transition falls
  inside the interval, which is the case we care about.

## Consequences

The code is ~40 lines and independent of any library's tie-breaking. It relies
on jiff for exactly two facts: the offset at an instant, and the list of
transitions after an instant. Both are plain facts from the tz database.

## How this could be wrong

- If the user *knows* which side of a fold they were born on, they should say so
  by giving a narrower interval; the tool cannot know.
- The model treats every instant in the preimage as equally likely. The fold
  half before and after the transition may not be equally plausible for a
  hospital's real clock practice.
- Zones with transitions that do not change the offset (rule renames) produce
  harmless extra cuts; the merge step removes the seam.

## Try to break it

`cargo test zone::preimage_property_around_real_transitions` verifies, for five
zones (including a 30-minute DST zone, and one that skipped a whole calendar
day), every transition from 2000 to 2030, that each piece's edges map *inside*
the civil interval and the instants just outside map *outside* it. This check
uses the database directly and does not share logic with `resolve`.
