# 0004. The birth zone is data inside the birth string, never code or ambient state

**Status:** Accepted **Implemented in:** `src/birth.rs` (zone annotation),
`src/zone.rs` (`Offset`, `Unknown` arms)

## Context

A wall-clock reading means nothing without the zone it was read in. The same
"09:00" is a different instant in Helsinki, Lagos, and Honolulu, by up to a day
in total. The program runs on *today's* machine, whose zone says nothing about
where you were born. There are three ways to get the zone wrong silently:
hardcode it, default to the machine's, or forget it exists.

## Decision

- The zone is part of the birth string: `...[Europe/Helsinki]`.
- It is **mandatory**. A missing zone is a hard error with a message, never a
  fallback to the machine's zone.
- Three forms: an **IANA name** (uses the historical rules in the tz database),
  a **fixed offset** (`+02:00`, `Z`), or **`unknown`**.
- `unknown` is honest about ignorance: the interval is widened to cover every
  offset from -12:00 to +14:00 (26 h of extra width), the model becomes **bounds
  only**, and no standard deviation is reported, because any distribution over
  zones would be invented.
- Nothing in the code mentions a specific zone. The default birth lives in
  `$XDG_CONFIG_HOME/age/birth` (ADR 0010), zone included.

## Alternatives considered

- **Default to the system zone:** convenient and wrong for everyone who was born
  somewhere else or travels. A wrong answer that looks right is the worst kind.
- **A separate `--zone` flag:** splits one datum into two, and a config file or
  environment variable could then disagree with the flag. One string cannot.
- **Assume UTC when missing:** same failure, only more consistent.
- **A prior over zones for `unknown`:** (e.g. weight by world population) would
  produce a reassuring number with no basis.

## Consequences

The user must write the zone once. Everything downstream is a pure function of
the string. `unknown` makes the dominant error visible in the report (26 h
dwarfs everything else), which is the point.

## How this could be wrong

- The tz database encodes the **legal** clock for a region, not the clock the
  hospital actually used. Before wide standardisation (early 20th century and
  before) those differ materially.
- The IANA name must exist in the host database; an old host may lack a newly
  created zone or carry outdated rules (the error message says so).
- The `-12:00..+14:00` range covers civil use today; historical local mean times
  reach about +/-16 h. For births after 1972 (the only ones accepted, ADR 0006)
  this does not matter.

## Try to break it

```
cargo test zone::
age '1999-03-14T09'              # must fail with a message about the zone
age '1999-03-14T09[unknown]'     # must report bounds only, no sigma
```
