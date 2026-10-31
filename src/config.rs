//! Where the default birth string comes from (docs/decisions/0010).
//!
//! Precedence: command-line argument, then `$AGE_BIRTH`, then the config file
//! `$XDG_CONFIG_HOME/age/birth` (falling back to `~/.config/age/birth`). The
//! birth is personal data, so it is never compiled in. The environment and the
//! file system are passed in as functions so precedence can be tested.

use crate::error::{Error, Result};
use std::path::PathBuf;

#[derive(Debug)]
pub struct Source {
    pub value: String,
    /// Human-readable origin, shown in the report.
    pub origin: String,
}

pub fn config_path(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let base = env("XDG_CONFIG_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| env("HOME").filter(|s| !s.is_empty()).map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("age").join("birth"))
}

/// First non-empty line that is not a `#` comment.
fn first_value(text: &str) -> Option<String> {
    text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).map(String::from)
}

pub fn resolve(
    arg: Option<&str>,
    env: &dyn Fn(&str) -> Option<String>,
    read: &dyn Fn(&PathBuf) -> Option<String>,
) -> Result<Source> {
    if let Some(a) = arg {
        return Ok(Source { value: a.to_string(), origin: "command-line argument".into() });
    }
    if let Some(v) = env("AGE_BIRTH").filter(|s| !s.trim().is_empty()) {
        return Ok(Source { value: v.trim().to_string(), origin: "$AGE_BIRTH".into() });
    }
    let path = config_path(env);
    if let Some(p) = &path {
        if let Some(v) = read(p).as_deref().and_then(first_value) {
            return Ok(Source { value: v, origin: format!("file {}", p.display()) });
        }
    }
    Err(Error::new(format!(
        "no birth time given. Pass one as an argument, set $AGE_BIRTH, or put it on one line in {}.\n\
         Example: 1990-06-15T14[Europe/Helsinki]   (see --help for the syntax)",
        path.map(|p| p.display().to_string()).unwrap_or_else(|| "$XDG_CONFIG_HOME/age/birth".into())
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |k| pairs.iter().find(|(a, _)| *a == k).map(|(_, v)| v.to_string())
    }

    #[test]
    fn precedence_is_argument_then_env_then_file() {
        let file = |_: &PathBuf| Some("# comment\n\n2000[Z]\n".to_string());
        let env = env_of(&[("AGE_BIRTH", "1999[Z]"), ("HOME", "/h")]);
        assert_eq!(resolve(Some("1980[Z]"), &env, &file).unwrap().value, "1980[Z]");
        assert_eq!(resolve(None, &env, &file).unwrap().value, "1999[Z]");
        let env = env_of(&[("HOME", "/h")]);
        let s = resolve(None, &env, &file).unwrap();
        assert_eq!(s.value, "2000[Z]");
        assert!(s.origin.contains("/h/.config/age/birth"));
    }

    #[test]
    fn xdg_wins_over_home() {
        let env = env_of(&[("XDG_CONFIG_HOME", "/x"), ("HOME", "/h")]);
        assert_eq!(config_path(&env).unwrap(), PathBuf::from("/x/age/birth"));
    }

    #[test]
    fn nothing_configured_is_an_error_that_says_what_to_do() {
        let env = env_of(&[("HOME", "/h")]);
        let e = resolve(None, &env, &|_| None).unwrap_err().to_string();
        assert!(e.contains("AGE_BIRTH") && e.contains("/h/.config/age/birth"));
    }
}
