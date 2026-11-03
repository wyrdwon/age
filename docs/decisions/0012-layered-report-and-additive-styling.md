# 0012. Layered report and additive styling

**Status:** Accepted **Implemented in:** `src/report.rs`
(`feat(report): group digits in printed numbers`), `src/render.rs` and
`src/main.rs` (`feat(render): structured document with additive styling`),
`src/report.rs` and `tests/cli.rs`
(`feat(report): rank error terms with variance shares`), `src/report.rs` and
`tests/cli.rs` (`feat(report): answer-first headline above the audit`),
`src/report.rs` (`feat(report): put year provenance on its own dim line`),
`src/zone.rs`, `src/render.rs` and `src/main.rs`
(`fix(report): group note numbers; tighten adr 0012 and headline test`)

Supersedes in part: ADR 0010 presentation clauses (see its status line).

## Context

The report has two audiences on one surface. The first wants the answer: how
old, roughly how sure, what limits it. The second wants the audit: every
interval, every error term, every convention, so the answer can be attacked.
Until now the report was the audit only, and the answer had to be dug out of it.

The SI-second age prints as `1148009300 ± 1000 s`. At ten digits the eye cannot
tell a billion from a hundred million without counting, and the uncertainty
(`1000`) is easy to confuse with the value's trailing zeros. The printed
`dominant` line names the largest error term but does not say how large it is
relative to the others, and the year definitions ran their provenance inline in
brackets, so the value column was ragged.

## Decision

**Digit grouping.** In the report body, the integer part of any printed number
with four or more integer digits gets a comma every three digits:
`1,148,009,300 ± 1,000 s`. Fractions are never grouped. The rule is universal:
the same text is produced in every output mode, never conditional on whether
stdout is a terminal. ISO dates, the kernel error (`±0.003508`) and the
provenance constants in year definitions are the deliberate exceptions (see the
last bullet of "How this could be wrong"). It is applied to each number
separately, so each side of `±` is grouped on its own. Implemented by
`group_digits` in `src/render.rs` (re-exported from `src/report.rs`; the `fold:`
and `gap:` notes in `src/zone.rs` call it too), which returns any string not
shaped `[-]digits[.digits]` (`NaN`, `inf`, empty) unchanged.

**Styling.** The report is built as a structured document (`src/render.rs`:
labelled blocks, continuation lines, a rule) and rendered to text at the edge.
Styling is additive: the plain rendering is exactly the pre-styling text, and
removing ANSI escapes from the styled rendering gives the plain rendering byte
for byte. Styling never adds or removes information. Palette: bold for block
labels (the padding stays outside the escape); dim for the rule line, the
`source:` and `note:` lines, and the `[...]` annotations on `birth` and `now`.
Verdict words such as "resolvable" stay plain. The only inputs are three: stdout
is a terminal, `NO_COLOR` is unset or empty, and `TERM` is set and not `dumb`
(`render::styling_enabled`). There is no force flag and no `--color` option, so
piped and redirected output is always plain. The invariant is tested in the
render layer (`styled_render_strips_to_plain_render`,
`styled_full_report_strips_to_plain`) rather than by scraping a pty, and by a
black-box test that piped output contains no escape.

**Ranking and quantification.** Each error term carries a *variance share*,
`s_i^2 / sum(s_j^2)` over the terms that have a standard uncertainty (the terms
add in quadrature because they are independent, so this is the fraction of the
combined variance that term contributes). Shares are computed only when a
distribution is justified (`birth_sigma` exists); in bounds-only mode every
share is absent. A share prints as `0%` if exactly zero, `<1%` below 1%, `>99%`
above 99%, otherwise rounded to a whole percent. The `dominant` line is the full
chain, terms ordered by uncertainty descending, each as `name sigma s (share)`,
joined with ` > `; a clock with no bound is not a ranked term and is appended as
`; system clock: no bound, not included in ±`. The `--budget` table gains a
share column (`-` when absent). All term text is built by one function
(`term_clause`), so the audit line and the headline cannot disagree.

*Fold threshold (derivation).* The headline may fold a term whose share is below
1%. Removing a term with variance share 0.01 scales the combined uncertainty by
`sqrt(1 - 0.01) = sqrt(0.99) = 0.99499`, a change of 0.501% of `u`. The printed
`u` has two significant digits, so the last-place unit is `10^k` for `u` in
`[10, 100) * 10^k`; the unit is therefore at least about 1% of `u` (at `u = 99`
it is `1/99 = 1.01%`). The shift, 0.501% of `u`, is at most about half a
last-place unit in the worst case (`0.501 / 1.01 = 0.50` units at `u = 99`; at
`u = 10` it is only 0.05 units). A shift of `d` units moves a rounded value by 0
or 1 unit, with probability about `d` of moving it. So folding a term with a
share under 1% moves the printed `u` by at most about one last-place unit, and
not at all in about half the cases at the worst `u` (more often at smaller `u`).
It does not leave the printed `u` unchanged, and the last digit can flip.
Folding is still reasonable because that movement is within the two-digit
precision the printed `u` already claims. The 1% threshold is a convention: the
argument shows 1% is tolerable, not that it is optimal.

In bounds-only mode the ranking compares the hull half-width of the birth term
against the other terms' sigma. That mixing of a bound with standard
uncertainties is pre-existing and is not changed here; no shares are shown
there, so it makes no quantitative claim.

**Headline.** The report opens with an answer-first block, then a rule, then the
audit unchanged below it:

```
age       1,148,039,890 ± 17 s
          36y 4m 15d 12h 57min 58s   counted on the Gregorian calendar, in Pacific/Auckland
          dominant: birth interval 17 s (>99%)
──────────────────────────────────────────────────────────────
```

Generated by
`age '1990-06-15T14:30[Pacific/Auckland]' --at-posix 1793456878 --cal-zone Pacific/Auckland`
(the birth is a placeholder, not real data; the fixed `--at-posix` makes the run
reproducible, and the first four output lines are the block above).

The rule is 62 box-drawing characters (`─`) from column 0. Line 1 is the same
string as the audit `age (SI)` line, built once (`age_line`). Line 2 is the
calendar summary; when an anniversary falls inside the birth interval it ends
`; years: N or N+1`. Line 3 is `headline_dominant`: terms ranked by uncertainty
(the same comparator, `ranked`, as the audit chain), each shown through
`term_clause` if its variance share is at least 1%, joined with ` · `. Terms
below 1% fold into one `rest <1%` clause (it aggregates terms that are each
below 1%, so their sum can approach 2% with two terms), printed only if a folded
term is above zero (an exactly-zero term is dropped silently) and omitted when a
single shown term already reads `>99%`. A stale leap table adds a fourth line,
the same `STALE_WARNING` text the audit prints (one constant).

*Never fewer caveats.* The headline may carry fewer details than the audit but
never fewer caveats. So: an unbounded clock is always named, last
(`system clock: no bound, not included in ±`); the stale-table warning is
repeated; a bounds-only age says `between ... (bounds only)` and its dominant
line carries `(bounds, no distribution)` right after the ranked terms (before
any unbounded-clock clause, which stays last); a straddled anniversary says
`years: a or b`.

*Clock-unbounded exclusion.* When the kernel gives no clock bound, the `±`
printed on the age leaves the clock out (`report.rs` sums an unbounded clock as
0 in the combined uncertainty). The `±` is therefore a lower bound on the
uncertainty, and the headline says so in the clause above rather than leaving it
to the audit.

*Bounds-only dominant.* With no distribution there are no shares and no `%`.
Terms with a nonzero value are listed in order of half-width (the birth term
carries the hull half-width), via `term_clause`, then the marker. Zero terms are
dropped. The bounds endpoints keep nine decimals: they are a transcription of
`fmt_ns_exact` (grouped integer part only; the fraction is not grouped), not a
rounded estimate.

**Measures layout.** Each year definition is two lines: a value line (`name`,
value, unit) and, directly under it, a dim provenance line indented two columns
past the name column. The provenance text is byte-identical to the old bracket
content without the brackets, `{days} d; {provenance}`, so no information is
added or removed. In bounds-only mode the value line also carries
`(bounds, no distribution)` between the value and the unit, so the value line is
"name, value, unit" only when a distribution exists. Provenance lines and
anniversary-pair lines share a two-space indent past the name column and differ
only by dim styling and content. Anniversary-pair lines are unchanged, plain,
and follow all definitions. With no measures selected there is no block.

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

- **Flat report, typography only**: keep one block and rely on grouping, bold
  labels and spacing. Credible and the smallest change, but the answer is still
  found by scanning the audit, and the ranking (how much each term matters)
  would have nowhere to live. Lost on the two-audience problem.

- **A summary flag (`--short`, `--brief`)**: gives the answer on request. Lost
  because the answer is what most readers want most of the time; making it the
  opt-in reverses that, and it adds a flag (a global constraint forbids one).

- **JSON or other machine output**: deferred, not rejected; ADR 0011 already
  lists `--json` as something to add when a consumer exists. Commas in numbers
  are a reason such a consumer should not parse the human report.

## Consequences

Large numbers are readable at a glance and the text uses no special space
characters. A script that parses the printed numbers must strip commas. Tests
that pin printed numbers pin the grouped form (`1,148,009,300 ± 1,000 s`). On a
terminal the labels are bold and annotations dim; anyone who dislikes that sets
`NO_COLOR`. Colour cannot be forced into a pipe. The report is longer by the
headline block (three to four lines and a rule), and the answer is the first
thing on screen.

## How this could be wrong

- **Comma locale.** The comma is the decimal separator in many locales, so
  `1,039` can be misread as 1.039. This is mitigated, not eliminated: the unit
  always follows the number, and `.` is always the decimal mark in this tool's
  output, so a number with a comma and a point (`1,148,009,238.000000000`) is
  unambiguous. A reader who sees only `1,039 s` with no other context could
  still misread it.
- **Headline read as more exact than the audit.** The headline shows fewer
  details, and a reader who stops there may take the age as certain to the
  printed digits. The mitigation is the "never fewer caveats" rule, and that the
  headline's age is the audit's string, not a recomputation. If a reader still
  mistakes it, the headline is too terse.
- **The 1% convention.** The fold threshold is a convention, not an optimum (see
  the derivation). A different threshold would hide or show different terms;
  nothing here proves 1% is the right one.
- **Independence inherited from 0010.** Variance shares are meaningful because
  the terms add in quadrature, which assumes they are independent (ADR 0010). If
  two terms were correlated, the shares would not sum to the combined variance
  and the ranking could mislead. This ADR does not test that assumption.
- **Styling drifting from content.** If a styled line is built from different
  text than its plain line, the two would diverge silently. The mitigation is
  that both come from one document, and the byte-identity tests
  (`styled_render_strips_to_plain_render`, `styled_full_report_strips_to_plain`)
  fail if they differ. They cannot catch styling that is wrong but consistent (a
  dim label, say).
- **Ungrouped provenance constants.** The only numbers of four or more digits
  left without commas are the constants inside year-definition provenance
  (`146097 d per 400 y`, `86400 SI s`). This is deliberate, not a violation:
  that text is byte-identical to the old bracket content (see Measures layout),
  and grouping it would change the provenance wording. The `fold:` and `gap:`
  notes are grouped (`total width 5,400 s > recorded 3,600 s`).

## Try to break it

- Run `cargo test --lib report::tests::group_digits_boundaries`, then look for a
  printed number in the report body that has four or more integer digits and no
  commas, or a grouped fraction. The provenance constants above are the only
  expected hits; `age '2026-10-25T03[Europe/Helsinki]' --at-posix 1793456878`
  must print `5,400 s` and `3,600 s` in the `note:` line
  (`cargo test --test cli fold_and_gap_notes_group_their_numbers`). Anything
  else is a new bug.
- Piped output must have no escape. In a terminal-like session:
  `script -qec "age 'YYYY-MM-DDTHH[Zone]' --at-posix 1793456878" /dev/null | cat -v`
  should show `^[[1m` and `^[[2m`; with `NO_COLOR=1` or `TERM=dumb` in front of
  `script`, or when stdout is a pipe (`age ... | cat -v`), it must show no `^[`.
- Bounds-only must not claim a distribution:
  `age '1990-06-15T14[unknown]' --at-posix 1793456878 | grep -n '%\|sigma'` must
  print nothing.
- Strip-ANSI diff: `cargo test styled` runs the two byte-identity tests; append
  a stray `X` to the `DIM` escape constant in `src/render.rs` and both must fail
  (checked by hand when this ADR was accepted).
- Headline against audit: the `age` line in the headline must be the same text
  as the `age (SI)` line
  (`cargo test --test cli headline_age_equals_audit_age`).
