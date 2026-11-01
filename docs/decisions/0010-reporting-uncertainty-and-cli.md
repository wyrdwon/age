# 0010. Report to the digits the uncertainty supports; plain-text CLI; config as data

**Status:** Accepted; presentation clauses superseded in part by 0012
**Implemented in:** `src/report.rs`, `src/config.rs`,
`src/main.rs` (`feat(cli): report, help, config precedence`)

## Context

The point of the tool is a number you can believe. Three presentation choices
decide whether it is believable: how many digits to print, how to combine error
terms, and how a user supplies inputs without baking personal data into code.

## Decision

**Digits (GUM).** Round the standard uncertainty `u` to two significant digits;
print the value to the same last decimal place. An age of `1148009290.37 s` with
`u = 1039 s` prints as `1148009300 +- 1000 s`, because every digit finer than
that is fiction. The SI-second age is formatted from exact integer nanoseconds
(not through a float) so the cut is exact.

**Combining terms.** The birth, clock and leap-table errors are independent, so
standard uncertainties add in quadrature:
`u = sqrt(u_birth^2 + u_clock^2 + u_leap^2)`. Terms: - *birth*: standard
deviation of the uniform mixture over the resolved pieces (`zone.rs`); for a
fold the mixture's spread includes the gap between pieces; - *clock*: kernel
max-error / sqrt(3) (uniform bound), 0 when `--at-posix` is supplied, **absent**
(not zero) when unsynced or unknown, and reported as such; - *leap table*: 0
within the horizon, a 1 s bound beyond it.

**Dominant term.** Every report ranks the terms, so a reader knows what to fix
first. If the zone is unknown there is no distribution: the report prints bounds
only and ranks by half-width.

**Years and calendar** inherit the combined `u` (ADR 0007, 0008).

**CLI.** Plain text, one labelled block per concern. Hand-parsed flags (six of
them). `--help` documents the full birth syntax with placeholder examples, never
real data. Exit status: 0 report, 1 no honest answer, 2 usage. `--at-posix` pins
"now" so output is reproducible (it is how the tests are exact). `--budget`
prints every term including those deliberately *not* modelled.

**Config as data.** Default birth precedence: argument, then `$AGE_BIRTH`, then
`$XDG_CONFIG_HOME/age/birth` (or `~/.config/age/birth`). The report prints which
source won. Nothing personal is compiled in or committed.

## Alternatives considered

- **One significant digit for `u`:** can misstate `u` by up to a factor of 2
  (e.g. 1.4 becomes 1); GUM recommends at most two.
- **Always print full precision:** reads as exact, misleads.
- **Linear sum of terms:** overstates the error when terms are independent.
- **Treat unsynced clock as 0 s error:** the failure we most want to avoid
  hiding. It is "unbounded" instead.
- **JSON output / `clap`:** useful if the tool becomes a library for other
  programs. The library API already separates computation (`report::compute`)
  from text; a `--json` flag is a small future addition (ADR 0011).
- **Birth in a compiled-in constant:** personal data in the repo.

## Consequences

The output is long by design; each line answers a question an auditor would ask.
Every number is traceable to an ADR.

## How this could be wrong

- **Independence** of the terms is assumed; e.g. a hospital clock error and a
  rounding habit may correlate.
- Modelling the clock bound as uniform is a convention.
- "Two significant digits" is a convention, not a theorem.
- Text output is not a stable machine interface.

## Try to break it

```
cargo test report:: --lib && cargo test --test cli
age --at-posix 1793456878 '1990-06-15T14[Z]'     # does the last printed digit exceed u?
```
Re-derive the age with an independent tool (the CLI test does so in Python) and
confirm it lies within the printed interval.
