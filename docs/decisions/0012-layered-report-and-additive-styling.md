# 0012. Layered report and additive styling

**Status:** Proposed **Implemented in:** `src/report.rs` (`feat(report): group
digits in printed numbers`)

This ADR is a skeleton. Only the digit-grouping decision is filled in; the
layered layout and the styling decision are added by the commits that
implement them.

## Context

The SI-second age prints as `1148009300 +- 1000 s`. At ten digits the eye cannot
tell a billion from a hundred million without counting, and the uncertainty
(`1000`) is easy to confuse with the value's trailing zeros.

## Decision

**Digit grouping.** In the report body, the integer part of any printed number
with four or more integer digits gets a comma every three digits:
`1,148,009,300 +- 1,000 s`. Fractions are never grouped. The rule is universal:
the same text is produced in every output mode, never conditional on whether
stdout is a terminal. ISO dates and the kernel error (`+-0.003508`) are not
grouped. It is applied to each number separately, so each side of `+-` is
grouped on its own. Implemented by `group_digits` in `src/report.rs`, which
returns any string not shaped `[-]digits[.digits]` (`NaN`, `inf`, empty)
unchanged.

## Alternatives considered

- **Thin space (U+2009) or narrow no-break space (the SI/ISO 80000 style)**:
  typographically correct and locale-neutral, but font and terminal support is
  uneven, and a copy-pasted number would carry a non-ASCII space that breaks
  parsing. Lost on rendering and copy-paste robustness.
- **Group only on a TTY**: keeps piped output machine-clean, but then the same
  report has two texts, and a pasted terminal capture would not match a file.
  Lost on "same text in every output mode".
- **No grouping**: the status quo; lost on readability of ten-digit values.

## Consequences

Large numbers are readable at a glance and the text is plain ASCII. A script
that parses the printed numbers must strip commas. Tests that pin printed
numbers pin the grouped form (`1,148,009,300 +- 1,000 s`).

## How this could be wrong

The comma is the decimal separator in many locales, so `1,039` can be misread as
1.039. This is mitigated, not eliminated: the unit always follows the number,
and `.` is always the decimal mark in this tool's output, so a number with a
comma and a point (`1,148,009,238.000000000`) is unambiguous. A reader who
sees only `1,039 s` with no other context could still misread it.

## Try to break it

Run `cargo test --lib report::group_digits_boundaries`, then look for a printed
number in the report body that has four or more integer digits and no commas,
or a grouped fraction. Any such number is a bug.
