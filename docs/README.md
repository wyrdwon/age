# How this project is documented

The goal: someone interested but not a specialist (in time metrology, in Rust,
in statistics) can pick any decision in this repo, understand *why it is what it
is*, see what else was possible, and try to prove it wrong.

## The four layers (read top to bottom, stop when satisfied)

1. **`PRIMER.md`**: the background physics and conventions, from scratch. No
   project knowledge assumed. Read once.
2. **`DESIGN.md`**: the map. Invariants, data flow, error budget, and an index
   linking every module to the decision that shaped it. One page per concern.
3. **`decisions/NNNN-*.md`** (ADRs): one file per decision, always the same
   shape (see `decisions/TEMPLATE.md`). This is where the reasoning lives.
4. **Code comments**: say *what invariant this line upholds* and cite the ADR,
   never narrate what the syntax does.

`TESTING.md` maps every claim in the docs to the check that would fail if it
were false (and says which checks are independent of our own code).

`COMPONENTS.md` is the cross-cut: every module and dependency, why it exists,
what it replaced, and what happens if you delete it. `GLOSSARY.md` defines every
term of art once.

## Anatomy of an ADR (why the template looks the way it does)

  | Section                 | The question it forces                                                                            |
  | ---                     | ---                                                                                               |
  | Context                 | What problem, in plain words, with a number or example?                                           |
  | Decision                | What exactly did we choose? One paragraph.                                                        |
  | Alternatives            | What else was credible, and why not? (A decision without rejected alternatives is an assumption.) |
  | Consequences            | What does this make easy, hard, or impossible?                                                    |
  | How this could be wrong | Which assumption, if false, invalidates the decision?                                             |
  | Try to break it         | A concrete command or test you can run yourself.                                                  |
  | Status                  | Proposed / Accepted / Superseded by NNNN.                                                         |

## Rules that keep the docs honest

- **R1.** A commit that changes behaviour touches the ADR it implements, or adds
  a new one, in the *same commit*. Docs never lag the code.
- **R2.** An ADR is never rewritten after acceptance. If the decision changes,
  add a new ADR and mark the old one `Superseded by`. History is the audit
  trail.
- **R3.** Every number in a doc (a constant, a magnitude, a date) is either
  derived in the doc, or cited, or covered by a test that fails if it is wrong.
- **R4.** Every ADR has a "How this could be wrong" section. If you cannot write
  one, you do not yet understand the decision.
- **R5.** Commit messages follow Conventional Commits; the body states which ADR
  the change implements.

## Suggested audit path

Read `PRIMER.md`, then `DESIGN.md`. Pick the decision you trust least and read
its ADR. Run its "Try to break it" step. If you can falsify the decision, that
is a bug report, not an embarrassment: the design is meant to be attacked.
