# 0012. Layered report and additive styling

**Status:** Proposed **Implemented in:** `src/report.rs` (`feat(report): group
digits in printed numbers`), `src/render.rs` and `src/main.rs` (`feat(render):
structured document with additive styling`)

This ADR is a skeleton. Only the digit-grouping and styling decisions are filled in; the
layered layout is added by the commit that implements it.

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

**Styling.** The report is built as a structured document (`src/render.rs`:
labelled blocks, continuation lines, a rule) and rendered to text at the edge.
Styling is additive: the plain rendering is exactly the pre-styling text, and
removing ANSI escapes from the styled rendering gives the plain rendering byte
for byte. Styling never adds or removes information. Palette: bold for block
labels (the padding stays outside the escape); dim for the rule line, the
`source:` and `note:` lines, and the `[...]` annotations on `birth` and `now`.
Verdict words such as "resolvable" stay plain. The only inputs are three:
stdout is a terminal, `NO_COLOR` is unset or empty, and `TERM` is set and not
`dumb` (`render::styling_enabled`). There is no force flag and no `--color`
option, so piped and redirected output is always plain. The invariant is
tested in the render layer (`styled_render_strips_to_plain_render`,
`styled_full_report_strips_to_plain`) rather than by scraping a pty, and by a
black-box test that piped output contains no escape.

## Alternatives considered

- **Thin space (U+2009) or narrow no-break space (the SI/ISO 80000 style)**:
  typographically correct and locale-neutral, but font and terminal support is
  uneven, and a copy-pasted number would carry a non-ASCII space that breaks
  parsing. Lost on rendering and copy-paste robustness.
- **Group only on a TTY**: keeps piped output machine-clean, but then the same
  report has two texts, and a pasted terminal capture would not match a file.
  Lost on "same text in every output mode".
- **No grouping**: the status quo; lost on readability of ten-digit values.
- **Color only, patched onto the printed strings**: colouring by post-processing
  finished text would have to find labels and annotations by pattern, and could
  not guarantee the strip-to-plain invariant. Lost on that guarantee; a
  structured document makes it a property of one function.
- **A `--color=always|never|auto` flag**: useful for pagers and CI logs, but the
  global constraint is no new flags. Deferred: `NO_COLOR` and `TERM` already
  cover disabling, and forcing colour into a pipe is the case it would add.

## Consequences

Large numbers are readable at a glance and the text is plain ASCII. A script
that parses the printed numbers must strip commas. Tests that pin printed
numbers pin the grouped form (`1,148,009,300 +- 1,000 s`). On a terminal the
labels are bold and annotations dim; anyone who dislikes that sets `NO_COLOR`.
Colour cannot be forced into a pipe.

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
