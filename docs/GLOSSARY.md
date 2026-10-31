# Glossary

Alphabetical. Each entry is intentionally short; `PRIMER.md` has the narrative.

- **Anomalistic year**: perihelion to perihelion, about 365.25964 d.
- **ADR**: Architecture Decision Record; one file per decision, see
  `docs/README.md`.
- **BIPM**: International Bureau of Weights and Measures; maintains TAI.
- **Bulletin C**: IERS announcement (January, July) of whether a leap second
  will occur.
- **Civil time**: the wall-clock time people use, defined by zone rules.
- **Conventional Commits**: commit-message format `type(scope): summary`.
- **DST**: daylight saving time; shifts a zone's offset seasonally.
- **Duration**: a difference between two instants on a uniform scale, in SI
  seconds.
- **Epoch**: the zero point of a time count. Here: 1970-01-01T00:00:00
  (labelled).
- **ERFA/SOFA**: reference libraries of time and astronomy algorithms; our test
  oracle.
- **Fold**: a local time that occurs twice (clocks go back).
- **Gap**: a local time that never occurs (clocks go forward).
- **GUM**: *Guide to the Expression of Uncertainty in Measurement* (JCGM 100).
- **Gregorian year**: 365.2425 days exactly (calendar rule over 400 years).
- **Half-open interval** `[lo, hi)`: includes `lo`, excludes `hi`; adjacent
  intervals tile without overlap.
- **Half-width (a)**: half of an interval's length.
- **Granularity**: the finest field a birth string states (year, month, day,
  hour, ...).
- **IANA tzdb**: the database of historical timezone rules.
- **IERS**: International Earth Rotation and Reference Systems Service.
- **Instant**: a single point on the timeline, independent of any clock label.
- **Julian year**: 365.25 days exactly.
- **Leap second**: a one-second step in UTC; 27 so far (all insertions).
- **LMT**: local mean time; the pre-standardisation offset of a place.
- **Newtype**: a one-field wrapper type so that units cannot be mixed by
  accident.
- **NTS/NTP**: network time protocols (not used by default; see ADR 0009).
- **Offset**: a zone's difference from UTC at an instant, e.g. +02:00.
- **POSIX time**: seconds-since-1970 count that ignores leap seconds.
- **Posix (type)**: our label type for such a count; cannot be subtracted.
- **Preimage**: the set of instants whose local reading falls in a given civil
  interval.
- **Sidereal year**: Earth's orbit relative to the stars, about 365.25636 d.
- **SI second**: 9,192,631,770 caesium-133 periods; the only unit we trust.
- **Standard uncertainty (u)**: one standard deviation. Uniform half-width `a`
  gives `a/√3`.
- **TAI**: International Atomic Time; uniform SI-second count.
- **TCG/TT**: relativistic time scales (geocentric coordinate time; terrestrial
  time). TT = TAI + 32.184 s.
- **Tropical year**: equinox to equinox, about 365.24219 d, drifting about −0.5
  s per century.
- **UT1**: time defined by Earth's rotation angle.
- **UTC**: TAI minus an integer number of seconds, kept within 0.9 s of UT1.
- **adjtimex / maxerror**: Linux call and field giving the kernel clock's own
  error bound.
