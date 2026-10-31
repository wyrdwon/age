//! One error type: a message meant for a human at a terminal.
//!
//! The program has a single failure mode that matters, "your input or your
//! machine cannot support an honest answer", so a typed error hierarchy would
//! be structure without a consumer (docs/decisions/0001).

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    pub fn new(msg: impl Into<String>) -> Self {
        Error(msg.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
