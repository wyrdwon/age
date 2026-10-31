# Design

This is the map. Detailed reasoning lives in `decisions/`; concepts in `PRIMER.md`.

## 1. Purpose and invariants

Report elapsed time since a birth instant, with an honest uncertainty.

- **I1** SI seconds are the invariant. Every other unit is a labelled, derived view.
- **I2** A birth is an interval with a stated distribution, not a point.
- **I3** Never print more digits than the uncertainty supports (GUM convention).
- **I4** No timezone is baked into code. Zone is a field of the datum.
- **I5** Every report names its dominant error term.
- **I6** Instants are integers (nanoseconds). Floats appear only in derived statistics.

## 2. Pipeline

```
 "1999-03-14T09[Europe/Helsinki][x-round=nearest]"          (placeholder, not real data)
        │ parse (ADR 0002)
        ▼
 civil interval  [lo, hi)  as wall-clock readings, plus zone spec
        │ resolve through zone rules (ADR 0003, 0004)
        ▼
 pieces of Posix instants   (fold → two pieces, gap → shrunk, unknown zone → wide bounds)
        │ leap-second table (ADR 0001)
        ▼
 pieces of Tai instants  ──►  mean, σ, hull
                                   │
 clock read (ADR 0007) ──► now: Tai ± bound
                                   ▼
       age = now − birth  (Duration, SI seconds, with σ)
                                   │
              ┌────────────────────┼─────────────────────┐
              ▼                    ▼                     ▼
      SI seconds / days   year-definition vector   calendar age (own zone)
         (ADR 0001)           (ADR 0005)              (ADR 0006)
```

## 3. Data model (informal)

```
Birth     { civil: PartialCivil, round: Nearest | Floor, zone: ZoneSpec }
ZoneSpec  = Named(IANA) | Offset(seconds) | Unknown
Resolved  { pieces: [(Posix, Posix)], model: Uniform | BoundsOnly, notes }
Age       { si: Duration ± σ, measures: [(Definition, value ± u)], calendar }
```

Serialised birth string: ISO 8601 partial timestamp (year, year-month, date,
date+hour, ..., fractional seconds), optionally `start/end`, followed by a
mandatory `[zone]` and optional `[x-round=nearest|floor]`. Stored in
`$XDG_CONFIG_HOME/age/birth` or `AGE_BIRTH`; never compiled in, since it is
personal data. Precedence: CLI argument, then env, then file.

## 4. Error budget

| Term | Magnitude | Handled by |
|---|---|---|
| Birth rounding (hour) | ±1800 s, u ≈ 1039 s | modelled (ADR 0002) |
| Unknown zone | up to 26 h wide | bounds only (ADR 0003) |
| "Which moment is birth?" | minutes | **not modelled**, documented |
| Year-definition spread | ≈ 2e-5 × age (Greg vs Jul) | reported per pair (ADR 0005) |
| Leap-second bookkeeping | exact, whole seconds | table + validity horizon (ADR 0001) |
| UT1 − UTC | < 0.9 s by construction | bounded, not computed (ADR 0008) |
| System clock | ms to s | read from kernel (ADR 0007) |
| Relativistic (TCG − TT) | ≈ 0.4 s per 20 y, only in a chosen frame | non-goal (ADR 0008) |

## 5. How this design could be wrong

- Birth time was truncated, or recorded in another zone than assumed: the bounds
  are then confidently wrong. The tool cannot detect this; `x-round` is explicit
  and echoed.
- tzdata encodes the *legal* clock, not the clock the hospital used.
- A uniform distribution understates tails if the record was a rough guess.
- Calendar-age conventions differ by culture and law; ours is anniversary-based.
- A stale leap table shifts results by whole seconds (mitigated by the horizon warning).

## 6. Non-goals (for now)

Network time, relativistic frames, pre-1972 UTC, multi-person support.

## 7. Index: module to decision

| Module | Responsibility | Decision |
|---|---|---|
| `time.rs` | `Duration`, `Posix`, `Tai` newtypes | 0001 |
| `civil.rs`, `birth.rs` | parsing, civil interval | 0002 |
| `zone.rs` | civil interval to instant pieces | 0003, 0004 |
| `scale.rs` | leap table, Posix to Tai | 0001 |
| `measures.rs` | year definitions | 0005 |
| `calendar.rs` | anniversary-based age | 0006 |
| `clock.rs` | read now and its error bound | 0007 |
| `report.rs`, `main.rs` | uncertainty formatting, CLI | 0009 |
| (whole project) | language and dependencies | 0010 |
