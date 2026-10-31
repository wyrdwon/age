# age

Report how old you are, in SI seconds, with an uncertainty you can trust.

Subtracting two dates is easy. Doing it *correctly* is not: your birth time is
only known to some precision, "a year" has at least four defensible lengths,
POSIX timestamps silently ignore leap seconds, and the timezone you were born
in is not the one you are in now. This tool treats those as the actual problem.
It never reports more digits than the uncertainty supports, and it names the
dominant source of error in every report.

**Status:** under construction; see `git log` (each commit is one design step).

## Where to start reading

| If you want to...                         | Read                      |
|-------------------------------------------|---------------------------|
| understand the time concepts from scratch | `docs/PRIMER.md`          |
| see how the design fits together          | `docs/DESIGN.md`          |
| audit one decision and its alternatives   | `docs/decisions/`         |
| know why each component/dependency exists | `docs/COMPONENTS.md`      |
| look up a term                            | `docs/GLOSSARY.md`        |
| know how docs and commits are kept honest | `docs/README.md`          |

## Build

```
cargo build --release      # needs a Rust toolchain; linker is clang (see .cargo/config.toml)
cargo test
```
