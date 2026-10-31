# Components

Every module and dependency: why it exists, what it replaced, what breaks if it
is removed. Rows are added in the same commit that adds the component (rule R1).

| Component | Kind | Why it exists | Alternative rejected | If removed | ADR |
|---|---|---|---|---|---|
| Rust + clang | toolchain | startup-dominated CLI; compile-time unit safety | Python, Go, C | n/a | 0001 |
| `error.rs` | module | one human-readable failure type | typed error enum (no consumer) | every `?` needs a new type | 0001 |
| `time.rs` | module | exact integer instants; labels cannot be subtracted | f64, i64 ns, plain i128 | silent precision and leap-second bugs | 0002 |
| `jiff` | dependency | historical zone rules and calendar arithmetic | hand-rolled tzdb, chrono | no zone support | 0001 |
| `libc` | dependency | `clock_gettime`, `adjtimex` | `nix`, `rustix` | no kernel error bound | 0001 |
| `civil.rs` | module | exact proleptic-Gregorian arithmetic and the zone-less `Naive` wall-clock type | jiff civil types (ties core logic to a dependency) | cannot hold the birth interval before zones apply | 0003 |
| `birth.rs` | module | partial-ISO parse; granularity-derived intervals; rounding modes | per-field rounding; point plus precision | each precision needs a special case | 0003 |
| `zone.rs` | module | exact instants for a wall-clock interval (fold, gap, unknown zone) | library disambiguation policies (pick one answer, hide the ambiguity) | fold/gap errors become silent hour-sized bias | 0004, 0005 |
| `scale.rs` | module | TAI conversion, embedded leap-second table, validity horizon, pre-1972 refusal | `CLOCK_TAI`; host `leap-seconds.list` only; crate tables | elapsed time silently ~5-6 s short for post-2000 births | 0006 |
| `measures.rs` | module | labelled table of year definitions, anniversary-gap between pairs | one "canonical" year | a hidden hours-sized choice in every answer | 0007 |
| `clock.rs` | module | read "now" plus the kernel's own sync state and error bound (only `unsafe` in the project) | network time; `CLOCK_TAI` | clock error becomes an invisible assumption | 0009 |
| `calendar.rs` | module | anniversary-based Y/M/D age in an explicit observing zone, with "N or N+1" near a birthday | deriving it from SI seconds | the everyday meaning of age is missing or silently zone-dependent | 0008 |
| `config.rs` | module | birth default from argument, `$AGE_BIRTH`, or config file; testable precedence | compiled-in constant (personal data in repo) | no default birth | 0010 |
| `report.rs` | module | statistics, GUM digit rule, dominant term, text report | print raw floats | false precision and hidden error terms | 0010 |
| `main.rs` | binary | flags, help, exit codes (hand-parsed) | `clap` (dependency tree for six flags) | no front end | 0010 |
| `tests/cli.rs` | tests | black-box checks incl. an independent Python calculation | unit tests only | end-to-end claims unverified | 0010 |
| `tests/oracle/` + `tests/oracle.rs` | tests | leap seconds and elapsed time checked against ERFA/SOFA via astropy (test-only, via `uv`) | trusting our own table | a mistyped table row ships unnoticed | 0006 |
