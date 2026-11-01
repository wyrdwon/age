# 0012. Layered report and additive styling

**Status:** Proposed **Implemented in:** `src/report.rs` (`feat(report): group
digits in printed numbers`), `src/render.rs` and `src/main.rs` (`feat(render):
structured document with additive styling`), `src/report.rs` and `tests/cli.rs`
(`feat(report): rank error terms with variance shares`), `src/report.rs` and
`tests/cli.rs` (`feat(report): answer-first headline above the audit`)

This ADR is a skeleton. The digit-grouping, styling, ranking and headline
decisions are filled in; the remaining layout is added by the commit that
implements it.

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

**Ranking and quantification.** Each error term carries a *variance share*,
`s_i^2 / sum(s_j^2)` over the terms that have a standard uncertainty (the terms
add in quadrature because they are independent, so this is the fraction of the
combined variance that term contributes). Shares are computed only when a
distribution is justified (`birth_sigma` exists); in bounds-only mode every
share is absent. A share prints as `0%` if exactly zero, `<1%` below 1%,
`>99%` above 99%, otherwise rounded to a whole percent. The `dominant` line is
the full chain, terms ordered by uncertainty descending, each as
`name sigma s (share)`, joined with ` > `; a clock with no bound is not a ranked
term and is appended as `; system clock: no bound, not included in +-`. The
`--budget` table gains a share column (`-` when absent). All term text is built
by one function (`term_clause`), so the audit line and the headline cannot
disagree.

*Fold threshold (derivation).* The headline may fold a term whose share is
below 1%. Removing a term with variance share 0.01 scales the combined
uncertainty by `sqrt(1 - 0.01) = sqrt(0.99) = 0.99499`, a change of 0.501% of
`u`. The printed `u` has two significant digits, so the last-place unit is
`10^k` for `u` in `[10, 100) * 10^k`; the unit is therefore at least about 1% of
`u` (at `u = 99` it is `1/99 = 1.01%`). The shift, 0.501% of `u`, is at most
about half a last-place unit in the worst case (`0.501 / 1.01 = 0.50` units at
`u = 99`; at `u = 10` it is only 0.05 units). A shift of `d` units moves a
rounded value by 0 or 1 unit, with probability about `d` of moving it. So
folding a term with a share under 1% moves the printed `u` by at most about one
last-place unit, and not at all in about half the cases at the worst `u` (more
often at smaller `u`). It does not leave the printed `u` unchanged, and the last
digit can flip. Folding is still reasonable because that movement is within the
two-digit precision the printed `u` already claims. The 1% threshold is a
convention: the argument shows 1% is tolerable, not that it is optimal.

In bounds-only mode the ranking compares the hull half-width of the birth term
against the other terms' sigma. That mixing of a bound with standard
uncertainties is pre-existing and is not changed here; no shares are shown
there, so it makes no quantitative claim.

**Headline.** The report opens with an answer-first block, then a rule, then
the audit unchanged below it:

```
age       1,148,039,890 +- 17 s
          36y 4m 15d 12h 57min 58s   counted on the Gregorian calendar, in Pacific/Auckland
          dominant: birth interval 17 s (>99%)
--------------------------------------------------------------
```

(the rule is 62 box-drawing characters from column 0). Line 1 is the same
string as the audit `age (SI)` line, built once (`age_line`). Line 2 is the
calendar summary; when an anniversary falls inside the birth interval it ends
`; years: 26 or 27`. Line 3 is `headline_dominant`: terms ranked by uncertainty
(the same comparator, `ranked`, as the audit chain), each shown through
`term_clause` if its variance share is at least 1%, joined with ` · `. Terms
below 1% fold into one `rest <1%` clause, printed only if a folded term is
above zero (an exactly-zero term is dropped silently) and omitted when a single
shown term already reads `>99%`. A stale leap table adds a fourth line, the
same `STALE_WARNING` text the audit prints (one constant).

*Never fewer caveats.* The headline may carry fewer details than the audit but
never fewer caveats. So: an unbounded clock is always named, last
(`system clock: no bound, not included in +-`); the stale-table warning is
repeated; a bounds-only age says `between ... (bounds only)` and its dominant
line ends `(bounds, no distribution)`; a straddled anniversary says
`years: a or b`.

*Clock-unbounded exclusion.* When the kernel gives no clock bound, the `+-`
printed on the age leaves the clock out (`report.rs` sums an unbounded clock as
0 in the combined uncertainty). The `+-` is therefore a lower bound on the
uncertainty, and the headline says so in the clause above rather than leaving
it to the audit.

*Bounds-only dominant.* With no distribution there are no shares and no `%`.
Terms with a nonzero value are listed in order of half-width (the birth term
carries the hull half-width), via `term_clause`, then the marker. Zero terms
are dropped. The bounds endpoints keep nine decimals: they are a transcription
of `fmt_ns_exact` (grouped integer part only; the fraction is not grouped), not
a rounded estimate.

**Measures layout.** Each year definition is two lines: a value line
(`name`, value, unit, nothing else) and, directly under it, a dim provenance
line indented two columns past the value column start. The provenance text is
byte-identical to the old bracket content without the brackets,
`{days} d; {provenance}`, so no information is added or removed. The value
line is then short enough to scan down as a column. Anniversary-pair
lines are unchanged, plain, and follow all definitions. With no measures
selected there is no block.

## Alternatives considered

- **Thin space (U+2009) or narrow no-break space (the SI/ISO 80000 style)**:
  typographically correct and locale-neutral, but font and terminal support is
  uneven. Lost on rendering robustness.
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

Large numbers are readable at a glance and the text uses no special space
characters. A script that parses the printed numbers must strip commas. Tests
that pin printed numbers pin the grouped form (`1,148,009,300 +- 1,000 s`). On a
terminal the labels are bold and annotations dim; anyone who dislikes that sets
`NO_COLOR`. Colour cannot be forced into a pipe.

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
