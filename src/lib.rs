//! `age` reports elapsed time since a birth as an SI-second duration with an
//! honest uncertainty. Start with `docs/README.md` for how the project is
//! documented, and `docs/DESIGN.md` for the map of how the pieces fit.

pub mod birth;
pub mod calendar;
pub mod civil;
pub mod clock;
pub mod config;
pub mod error;
pub mod measures;
pub mod render;
pub mod report;
pub mod scale;
pub mod time;
pub mod zone;
