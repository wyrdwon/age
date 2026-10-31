# 0001. Rust, a static binary, and three small dependencies

**Status:** Accepted **Implemented in:** `Cargo.toml`, `.cargo/config.toml`,
`src/error.rs`

## Context

The computation is microseconds of integer arithmetic. So for a command-line
tool the wall time is dominated by *process startup*, not by the algorithm. "As
fast as possible" therefore means "start instantly", which favours a native
static binary over an interpreter. "As readable as possible" and the stated risk
of scope creep mean we also want types that stop unit mix-ups (seconds vs
nanoseconds, UTC labels vs atomic time) at compile time, not at 3 a.m.

Two parts of the problem are genuinely hard to write correctly ourselves:
historical timezone rules (a database of political decisions) and anniversary
arithmetic (month lengths, clamping). These we should *borrow*.

## Decision

- **Language: Rust.** Newtypes and enums give the unit safety; 128-bit integers
  are built in; the result is one native binary.
- **`jiff`** supplies timezone rules (IANA tzdb) and calendar arithmetic.
  Nothing else from it: our own instant types and parser carry the core logic so
  the reasoning is auditable in this repo (ADR 0002, 0003).
- **`libc`** supplies `clock_gettime` and `adjtimex` (ADR 0009). The only
  `unsafe` lives in `clock.rs`.
- **No CLI framework.** The flag set is small; parsing by hand is ~40 lines and
  removes a large dependency tree (ADR 0010).
- **Python + astropy as a test-only oracle** (not a runtime dependency): the
  reference implementation (ERFA/SOFA) is the best available ground truth for
  time scales, and Python is the right place to run it.
- **Linker: clang** (`.cargo/config.toml`): a toolchain preference, isolated so
  it cannot leak into the code.

## Alternatives considered

- **Python (+ astropy/zoneinfo):** the most readable, the best oracle, and
  start-up in the tens of milliseconds (versus about a millisecond for a static
  binary; measure it, see below). Loses on the stated speed requirement and has
  no compile-time unit safety. Kept as the oracle, where its strengths apply.
- **C/C++ (clang):** equal startup; but no tzdb story, manual memory handling,
  and weaker protection against unit mix-ups.
- **Go:** fast start, embedded tzdata. But its idiomatic `time.Time` uses 64-bit
  nanoseconds, covering only about 1678 to 2262; this project wants to survive
  "centuries or millennia" (ADR 0002).
- **TypeScript on bun:** BigInt works, but startup is an order of magnitude
  above a static binary and there is no tzdb without a heavier library.
- **`chrono`:** larger surface, historically more sharp edges around leap
  seconds and zones. **`time`:** no tzdb. **`hifitime`:** excellent scientific
  time scales and a leap table; heavier than the ~30 lines of table we need
  (revisit if relativistic scales are added, ADR 0011).
- **`clap`:** pleasant, but a dependency tree for six flags.

## Consequences

Easy: unit safety, one artifact, no runtime. Hard: contributors need a Rust
toolchain; the tzdb must exist on the host (jiff bundles a copy only on
platforms lacking one, see `Cargo.toml` features).

## How this could be wrong

- If scope creep ever means a GUI, a service, or heavy numerics, a different
  stack may fit better. The core library (`src/lib.rs`) is deliberately free of
  I/O so it could be reused.
- If startup is *not* what the user actually feels (e.g. the tool becomes a
  long-running process), the Python-vs-Rust argument weakens.
- Host tzdata can be older than the birth zone's last rule change.

## Try to break it

```
cargo build --release
hyperfine './target/release/age --help' 'python3 -c pass'    # or: perf stat -r 50
```
If the difference is not large, the speed argument is weak; say so in a new ADR.

## Erratum (added with `docs/TESTING.md`, per rule R2: the original text above is unchanged)

This ADR said a Python start-up is "in the tens of milliseconds". Measured, a
*bare* `python3 -c pass` is about 10 ms against about 1.8 ms for this binary:
roughly 6x, not an order of magnitude. Imports (tz and time libraries) would add
to Python's side, but we did not measure that. The decision stands: the margin
is real, and the other reasons (compile-time unit safety, one static artifact)
do not depend on it.
