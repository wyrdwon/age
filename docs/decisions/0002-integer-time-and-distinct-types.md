# 0002. Instants are 128-bit integer nanoseconds, in distinct types

**Status:** Accepted **Implemented in:** `src/time.rs`
(`feat(time): Tai/Posix/Duration newtypes`)

## Context

Floating-point time is the classic silent error. A 64-bit float has 53 bits of
mantissa. A Unix timestamp today is about 1.8e9 s, which uses 31 bits, leaving
22 for the fraction: adjacent values are roughly 0.2 µs apart. Add a few more
operations and nanoseconds are gone, with no warning. (`time.rs` has a test that
shows a 1 ns difference vanishing at today's epoch.)

Separately, the POSIX clock lies about elapsed time across leap seconds
(`docs/PRIMER.md` section 6). If a plain integer represents both "POSIX label"
and "atomic count", subtracting two labels compiles and returns a wrong answer.

## Decision

`Duration`, `Tai` and `Posix` are newtypes over `i128` nanoseconds. -
`Tai - Tai = Duration`; `Tai ± Duration = Tai`. - `Posix` has **no
subtraction**. To measure elapsed time you must convert to `Tai` (ADR 0006). The
compiler enforces this (see the `compile_fail` doctest). - `f64` appears only in
`Duration::as_secs_f64`, for presentation and derived statistics. Instants never
round-trip through floats.

## Alternatives considered

- **f64 seconds:** see above; precision loss is silent.
- **i64 nanoseconds:** exact, fast, and what many libraries use, but the range
  is about ±292 years around 1970. It would fail the "centuries and millennia"
  exercise this project is meant to be.
- **(i64 seconds, u32 nanoseconds) pair:** huge range, but every operation needs
  carry/borrow logic: more code, more bugs, nothing gained for a CLI.
- **`jiff::Timestamp` / `std::time::SystemTime` as the core type:** their ranges
  and semantics are platform- or library-defined. We use jiff for zone rules
  only.
- **One plain `i128` type for everything:** least code, and exactly the failure
  mode we are guarding against.

## Consequences

Arithmetic is exact and range is effectively unbounded. Types document intent at
every call site. Cost: 16-byte values and 128-bit arithmetic, irrelevant at this
scale. Anything wanting sub-nanosecond resolution is out of scope.

## How this could be wrong

- If sub-nanosecond physics (e.g. relativistic rate corrections) is ever needed
  it must be handled as a separate correction, not by widening this type.
- `Tai` is "counted from the label 1970-01-01T00:00:00 TAI". Before 1972 that
  label has no consistent relation to UTC; we therefore refuse pre-1972 input
  (ADR 0006) instead of pretending otherwise.

## Try to break it

`cargo test` runs the doctests. Edit `time.rs` to add `impl Sub for Posix`: the
`compile_fail` doctest will start failing, which is the intended alarm.
