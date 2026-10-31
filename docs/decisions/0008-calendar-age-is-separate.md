# 0008. Calendar age is a separate, integer-valued section with its own zone

**Status:** Accepted **Implemented in:** `src/calendar.rs`
(`feat(calendar): anniversary-based age`)

## Context

People also mean "27 years, 7 months, 17 days". That is a different kind of
quantity from elapsed seconds: it counts *anniversaries on a wall calendar*. It
is integer-valued, depends on month lengths and day clamping, and depends on
**which zone's calendar you read it in**: the same instant is already the 15th
in Auckland while it is still the 14th in Honolulu, and a zone's DST rules can
move an anniversary by an hour even within one place (the test shows New York in
1999 vs 2026). This adds a second zone degree of freedom, separate from the
birth zone (ADR 0004).

## Decision

- A separate report section, `calendar`, never mixed into the duration lines.
- Observing zone is `--cal-zone` (default: the machine's zone) and is **always
  printed**, so the dependence is visible.
- The finest unit shown is the largest of second/minute/hour/day that is not
  finer than the age's standard uncertainty (`honest_unit`): with sigma around
  1000 s the answer stops at minutes, not at fictional seconds.
- Whole years are tested at both ends of the birth interval. If an anniversary
  falls inside it, the report prints "N or N+1 years" instead of guessing.
- Arithmetic is delegated to jiff, which implements the calendar rules; we
  decide only the inputs and the display precision.

## Alternatives considered

- **Compute from SI seconds / a year length:** is exactly the thing the vector
  of year definitions (ADR 0007) already does; calendar age is the *other*
  meaning and cannot be derived from it.
- **Reuse the birth zone:** conflates two questions. You may be asked your age
  where you are now, not where you were born.
- **Hand-written month arithmetic:** the day-clamping rules (31 Jan + 1 month)
  are a classic source of bugs; borrowing a maintained implementation is the
  point of the dependency (ADR 0001).

## Consequences

The report may say "26 or 27 years" near a birthday. That is correct, not
indecisive.

## How this could be wrong

- Conventions differ: some legal systems place a 29 February birthday's
  anniversary on 28 Feb, others on 1 Mar. We inherit jiff's rule.
- **A jiff quirk we hit:** asking jiff to round a calendar-relative span to
  `Second` or `Day` returned wrong years in the tested version (P27Y2DT23H30M
  where the exact span is P26Y11M30DT23H30M). We therefore take the exact span
  and truncate by omitting finer fields. A regression test covers the straddle
  case.
- If the true uncertainty is a fold (ADR 0005), the interval ends fed to
  calendar arithmetic are the hull's, which slightly overstates straddling.

## Try to break it

```
age --cal-zone Pacific/Honolulu <birth>
age --cal-zone Pacific/Auckland <birth>     # can differ by a day near a birthday
cargo test calendar::
```
