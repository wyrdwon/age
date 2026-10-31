# Primer: why "how old am I?" is harder than subtraction

No prior knowledge assumed. Each section ends with the consequence for this
project. Terms in *italics* are in `GLOSSARY.md`.

## 1. Three hidden choices

"Your age is now minus birth" hides three decisions:

1. **Which seconds?** Seconds of atomic time, or seconds that follow the Earth's
   rotation? They disagree, by up to 0.9 s today and without limit over history.
2. **Which instants?** Your birth was recorded as a wall-clock reading, in some
   place, in some rule-set of daylight saving, rounded some way. That is not yet
   a moment in time.
3. **Which year?** If the answer is "27.6 years", which *year* is that?

Each is a source of error you can write down and bound. That is the whole
project.

## 2. The second

Since 1967 the *SI second* is defined as 9,192,631,770 periods of a particular
transition in caesium-133. It is a physical constant: one second now is the same
duration as one second in 1990. **This project treats the SI second as the only
true unit.** Everything else is derived and labelled.

## 3. The day does not have a fixed length

The Earth's rotation is irregular (tides, the atmosphere, the core). The mean
solar day has been within a few milliseconds of 86,400 SI seconds in recent
decades but wanders. If time were defined by rotation (**UT1**), seconds would
not be uniform. Atomic time (**TAI**) is uniform but drifts away from the Sun.

## 4. The time scales, in one table

  | Scale          | What it counts                                                                    | Uniform?   | Maintained by |
  | ---            | ---                                                                               | ---        | ---           |
  | **TAI**        | SI seconds from an atomic-clock ensemble                                          | yes        | BIPM          |
  | **UTC**        | TAI shifted by a whole number of seconds (leap seconds), kept within 0.9 s of UT1 | no (steps) | BIPM + IERS   |
  | **UT1**        | Earth's rotation angle expressed as time                                          | no         | IERS          |
  | **TT**         | TAI + 32.184 s; idealised time at sea level                                       | yes        | convention    |
  | **POSIX time** | a counter that pretends every UTC day has 86,400 s                                | no         | the OS        |

TAI − UTC is 37 s today (since 2017-01-01).

**Consequence:** the internal scale is TAI, because durations must be computed
on a uniform scale. UTC and POSIX are *labels* we convert from.

## 5. Leap seconds

To keep UTC near UT1, a second is occasionally inserted at the end of 30 June or
31 December, shown as `23:59:60`. There have been 27 since 1972; the last was at
the end of 2016. IERS announces each decision twice a year in *Bulletin C*; the
July 2026 bulletin (No. 72) confirmed none at the end of 2026.

Leap seconds are announced only months ahead. A table of them therefore has a
**validity horizon**: past it, the table might be missing a leap second and the
result is silently off by one second. We store the horizon and warn.

Before 1972, UTC had no leap seconds: it used fractional "rubber seconds" and
adjustable frequency. Elapsed SI time cannot be computed from those labels
without a historical model, so we refuse rather than guess.

## 6. POSIX time lies about duration

POSIX (`time_t`, `Date.now()`, `CLOCK_REALTIME`) gives each UTC day exactly
86,400 seconds, so a leap second has no number of its own. Example:
`2016-12-31T23:59:59Z` and `2017-01-01T00:00:00Z` differ by 1 s in POSIX but by
**2 SI seconds** in reality. A naive `now - birth` for someone born around 2000
is about 5 seconds short (five leap seconds since 2000), enough to matter at
second-level precision.

**Consequence:** our code distinguishes a `Posix` label from a `Tai` count in
the type system, and only `Tai` values can be subtracted.

## 7. Wall-clock time

A birth certificate records a *local* reading ("09:00"). To get an instant you
need the zone's rules *as they were then*. The IANA tz database encodes these
rules, historically. Two traps:

- **Fold:** when clocks go back, a reading like 03:30 happens twice. One
  reading, two instants.
- **Gap:** when clocks go forward, a reading like 03:30 never happens.

Also: the zone you were *born* in is data about you, not about your computer.
Using the machine's zone silently is a bug.

## 8. "Year" has at least four lengths

  | Definition | Length (days)    | What it is                                               |
  | ---        | ---              | ---                                                      |
  | Gregorian  | 365.2425 exactly | the civil calendar's leap rule averaged over 400 years   |
  | Julian     | 365.25 exactly   | the older calendar's rule                                |
  | Tropical   | about 365.24219  | seasons to seasons (equinox to equinox), slowly changing |
  | Sidereal   | about 365.25636  | Earth around the Sun relative to the stars               |

(The anomalistic year, perihelion to perihelion, is about 365.25964.) At age 20
the Gregorian and Julian counts differ by roughly 13,000 s, several times larger
than the uncertainty of a birth time known to the hour. The disagreement is real
and measurable. Picking one would be an arbitrary choice presented as a fact.

**Consequence:** the report is a *vector* over definitions, each labelled.

## 9. Uncertainty

A birth time "known to the hour" and *rounded* means the true time lies in a
window of ±30 minutes around the recorded hour. If you know nothing else, the
fairest model is "equally likely anywhere in the window" (a *uniform
distribution*). A uniform distribution of half-width `a` has standard deviation
`a/√3`. For ±1800 s that is about 1039 s.

The international convention for reporting (*GUM*) is: round the uncertainty to
about two significant digits, then print the value to the same decimal place. A
number like `870123456.789 ± 1000 s` is wrong because the last digits are
fiction. This tool cuts them off.

## 10. Reading list

- BIPM, *The International System of Units (SI brochure)*: the second.
- IERS, *Bulletin C* and Conventions (2010): UTC, leap seconds, UT1.
- IAU SOFA / ERFA: reference algorithms for time scales.
- JCGM 100:2008, *GUM*: reporting measurement uncertainty.
- IANA tz database theory file: why civil time is a mess.
- Feynman, *Cargo Cult Science*: why we print the bound along with the value.
