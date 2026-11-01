# age

Report how old you are, in SI seconds, with an uncertainty you can trust.

Subtracting two dates is easy. Doing it *correctly* is not: your birth time is
only known to some precision, "a year" has at least four defensible lengths,
POSIX timestamps silently ignore leap seconds, and the timezone you were born in
is not (necessarily) the one you are in now. This tool treats those as the
actual problem. It never reports more digits than the uncertainty supports, and
it names the dominant source of error in every report.

## Use

```
age 'YYYY-MM-DDTHH[:mm[:ss]][Area/Location]'          # placeholder birth; zone is mandatory
age                                           # uses $AGE_BIRTH or ~/.config/age/birth
age --measures all --budget --cal-zone Pacific/Auckland
age --help                                    # full birth syntax
```

The birth string is a partial ISO timestamp plus the zone it was recorded in.
`[x-round=nearest]` means the record was rounded; `[x-round=floor]` means it
labels a span. Put your default on one line in `~/.config/age/birth`; it is
never compiled in.

Output is styled (bold labels, dim notes) only when stdout is a terminal; set
`NO_COLOR` to turn styling off. Piped output is always plain.

## Where to start reading

  | If you want to...                           | Read                                          |
  | ------------------------------------------- | --------------------------------------------- |
  | understand the time concepts from scratch   | [docs/PRIMER.md](docs/PRIMER.md)              |
  | see how the design fits together            | [docs/DESIGN.md](docs/DESIGN.md)              |
  | audit one decision and its alternatives     | [docs/decisions/](docs/decisions/)            |
  | know why each component/dependency exists   | [docs/COMPONENTS.md](docs/COMPONENTS.md)      |
  | look up a term                              | [docs/GLOSSARY.md](docs/GLOSSARY.md)          |
  | see which check backs which claim           | [docs/TESTING.md](docs/TESTING.md)            |
  | know how docs and commits are specified     | [docs/README.md](docs/README.md)              |

## Build

```
cargo build --release      # needs a Rust toolchain; linker is clang (see .cargo/config.toml)
cargo test
```
