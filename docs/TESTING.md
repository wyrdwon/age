# Testing: which claim is checked by what

A design document makes claims. This file maps each one to the check that would
fail if it were false, so you can audit the claims without trusting the prose.

  | Claim (where made)                                                       | Check                                                     | Independent of our code?      |
  | ---                                                                      | ---                                                       | ---                           |
  | Posix labels cannot be subtracted (ADR 0002)                             | `compile_fail` doctest in `src/time.rs`                   | compiler                      |
  | f64 loses a nanosecond at today's epoch (ADR 0002)                       | `time::tests::f64_would_lose_nanoseconds...`              | arithmetic                    |
  | Calendar day-count is exact over 1600-2400 (ADR 0003)                    | `civil::tests::roundtrip_every_day...`                    | round trip                    |
  | Rounding acts on the whole timestamp (ADR 0003)                          | `birth::tests::nearest_rounding_acts...`                  | by hand                       |
  | Fold gives two pieces and a wider total; gap shrinks (ADR 0005)          | `zone::tests::fold_...`, `gap_...`                        | hand-derived UTC times        |
  | Preimage property at every real transition 2000-2030, 5 zones (ADR 0005) | `zone::tests::preimage_property_around_real_transitions`  | tz database, not our resolver |
  | 27 leap seconds, ordered, June/December only (ADR 0006)                  | `scale::tests::table_is_ordered...`                       | structure                     |
  | TAI-UTC and elapsed SI seconds match ERFA/SOFA (ADR 0006)                | `tests/oracle.rs` against `tests/golden/oracle.tsv`       | **ERFA via astropy**          |
  | Leap second adds 1 s across 2016-12-31 (PRIMER s.6)                      | `scale::tests::leap_second_is_counted...`, oracle rows    | ERFA                          |
  | "5 s short for a 2000 birth" (PRIMER s.6)                                | `scale::tests::primer_claim_five_leap_seconds_since_2000` | table                         |
  | Gregorian vs Julian differ ~13,000 s at age 20 (PRIMER s.8, ADR 0007)    | `measures::tests::primer_claim...`                        | arithmetic                    |
  | An anniversary inside the birth interval gives "N or N+1" (ADR 0008)     | `calendar::tests::straddling...`                          | by hand                       |
  | Printed digits match the uncertainty (ADR 0010)                          | `report::tests::gum_digits...`, `exact_ns_formatting...`  | by hand                       |
  | One full report is right to the second (ADR 0010)                        | `tests/cli.rs::age_matches_an_independent_calculation...` | **Python datetime**           |
  | Config precedence: argument, env, file (ADR 0010)                        | `config::tests`, `cli::env_and_file_defaults...`          | -                             |
  | Unknown zone gives bounds, no sigma (ADR 0004)                           | `zone::tests::unknown_zone...`, `cli::unknown_zone...`    | -                             |
  | Stale leap table is flagged, not hidden (ADR 0006)                       | `cli::stale_leap_table_is_flagged...`                     | -                             |
  | Digit grouping at 3, 4 and 10 digits; fractions, signs, NaN (ADR 0012) | `report::tests::group_digits_boundaries`                  | by hand                       |
  | Variance shares are `s_i^2 / sum(s_j^2)` (ADR 0012)                      | `report::tests::shares_are_variance_fractions`            | hand-derived                  |
  | Headline ranks, folds and keeps every caveat (ADR 0012)                  | `report::tests::headline_*`, `bounds_only_unsynced_stale...`, `cli::headline_comes_first`  | -                             |
  | Fold and gap notes group their numbers (ADR 0012)                        | `cli::fold_and_gap_notes_group_their_numbers`             | -                             |
  | Styled text strips to plain text, byte for byte (ADR 0012)               | `render::tests::styled_render_strips_to_plain_render`, `report::tests::styled_full_report_strips_to_plain` | -        |
  | Piped output has no escape sequences (ADR 0012)                          | `cli::piped_output_has_no_escape_sequences`               | -                             |

Run everything: `cargo test`.

## Regenerating the oracle

```
uv run tests/oracle/gen.py     # needs network once; astropy is a test-only tool
cargo test --test oracle       # offline thereafter
```

The golden file is deterministic (fixed seed). It samples 400 random instants
between 1972 and mid-2027, the instants just before and after every leap-second
boundary, and 300 random pairs for elapsed time.

## A test that tests the tests (mutation check)

Change one row of `scale::TABLE` (for example `(2012, 7, 1, 35)` to `36`) and
run `cargo test --test oracle`: both oracle tests fail. This was run when the
oracle was added; do it again after any edit to the table.

## Measurements behind the speed claim (ADR 0001)

Median of 200 process launches, release build, on the development machine (a
container; absolute numbers will differ on yours, the ratio is the point):

  | Command | Median wall time |
  | --- | --- |
  | `age '1990-06-15T14[Europe/Helsinki]' --at-posix ...` | 1.8 ms |
  | `age --help` | 1.2 ms |
  | `python3 -c pass` (bare interpreter, no imports) | 10.4 ms |

Release binary size: about 0.8 MB. Reproduce with `hyperfine` or a short loop.
Python with `zoneinfo` and a time library imported would be slower still; we did
not measure that.
