//! Structured report document and its two renderings: plain text and
//! additively styled text (docs/decisions/0012).
//!
//! Styling never adds information: removing the ANSI escapes from the styled
//! rendering gives the plain rendering byte for byte.

pub const LABEL_W: usize = 10;

/// Comma-group the integer part of one formatted number when it has 4+ digits
/// (docs/decisions/0012). Anything not shaped `[-]digits[.digits]` is returned
/// unchanged; the fraction is never grouped.
pub fn group_digits(num: &str) -> String {
	let (sign, rest) = match num.strip_prefix('-') {
		Some(r) => ("-", r),
		None => ("", num),
	};
	let (int, frac) = match rest.split_once('.') {
		Some((i, f)) => (i, Some(f)),
		None => (rest, None),
	};
	let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
	if !digits(int) || frac.is_some_and(|f| !digits(f)) || int.len() < 4 {
		return num.to_string();
	}
	let mut out = String::from(sign);
	for (i, c) in int.chars().enumerate() {
		if i > 0 && (int.len() - i) % 3 == 0 {
			out.push(',');
		}
		out.push(c);
	}
	if let Some(f) = frac {
		out.push('.');
		out.push_str(f);
	}
	out
}

const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const RESET: &str = "\x1b[0m";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
	Plain,
	Dim,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seg {
	pub text: String,
	pub style: Style,
}

pub fn plain(t: impl Into<String>) -> Seg {
	Seg {
		text: t.into(),
		style: Style::Plain,
	}
}

pub fn dim(t: impl Into<String>) -> Seg {
	Seg {
		text: t.into(),
		style: Style::Dim,
	}
}

#[derive(Clone, Debug)]
enum Line {
	Row { label: String, segs: Vec<Seg> },
	Rule,
}

#[derive(Clone, Debug, Default)]
pub struct Doc {
	lines: Vec<Line>,
}

impl Doc {
	pub fn new() -> Self {
		Self::default()
	}

	/// A line with a label in the label column.
	pub fn block(&mut self, label: &str, segs: Vec<Seg>) {
		self.lines.push(Line::Row {
			label: label.into(),
			segs,
		});
	}

	/// A line with a blank label column.
	pub fn cont(&mut self, segs: Vec<Seg>) {
		self.block("", segs);
	}

	/// Multi-line plain text: the first line is labelled, the rest continue.
	pub fn text(&mut self, label: &str, text: &str) {
		for (i, l) in text.lines().enumerate() {
			self.block(if i == 0 { label } else { "" }, vec![plain(l)]);
		}
	}

	/// A dim horizontal rule, `LABEL_W + 52` columns wide, from column 0.
	pub fn rule(&mut self) {
		self.lines.push(Line::Rule);
	}

	pub fn render(&self, styled: bool) -> String {
		let mut out = String::new();
		for line in &self.lines {
			match line {
				Line::Rule => {
					let r = "\u{2500}".repeat(LABEL_W + 52);
					if styled {
						out.push_str(&format!("{DIM}{r}{RESET}"));
					} else {
						out.push_str(&r);
					}
				}
				Line::Row { label, segs } => {
					if styled && !label.is_empty() {
						out.push_str(&format!("{BOLD}{label}{RESET}"));
					} else {
						out.push_str(label);
					}
					for _ in label.chars().count()..LABEL_W {
						out.push(' ');
					}
					for s in segs {
						if styled && s.style == Style::Dim && !s.text.is_empty() {
							out.push_str(&format!("{DIM}{}{RESET}", s.text));
						} else {
							out.push_str(&s.text);
						}
					}
				}
			}
			out.push('\n');
		}
		out
	}
}

/// Style only an interactive, colour-capable terminal: stdout is a TTY,
/// `NO_COLOR` is unset or empty, and `TERM` is set and not `dumb`.
pub fn styling_enabled(stdout_is_tty: bool, no_color: Option<&str>, term: Option<&str>) -> bool {
	stdout_is_tty && no_color.map_or(true, |v| v.is_empty()) && term.is_some_and(|t| t != "dumb")
}

/// Remove CSI escape sequences (`ESC [ ... final-byte`).
#[cfg(test)]
pub(crate) fn strip_ansi(s: &str) -> String {
	let mut out = String::new();
	let mut it = s.chars();
	while let Some(c) = it.next() {
		if c == '\x1b' {
			for n in it.by_ref() {
				if ('@'..='~').contains(&n) && n != '[' {
					break;
				}
			}
		} else {
			out.push(c);
		}
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn plain_render_matches_the_legacy_layout() {
		let mut d = Doc::new();
		d.block("age (SI)", vec![plain("x")]);
		d.cont(vec![plain("y")]);
		assert_eq!(d.render(false), "age (SI)  x\n          y\n");
	}

	#[test]
	fn styled_render_strips_to_plain_render() {
		let mut d = Doc::new();
		d.block("birth", vec![plain("1990"), dim("   [note]")]);
		d.cont(vec![dim("source: test")]);
		d.rule();
		d.text("age", "a\nb");
		assert_eq!(strip_ansi(&d.render(true)), d.render(false));
		assert!(d.render(true).contains('\x1b'));
		assert!(!d.render(false).contains('\x1b'));
		assert!(d.render(true).contains("\x1b[1mbirth\x1b[0m     "));
	}

	#[test]
	fn rule_is_62_wide_from_column_zero() {
		let mut d = Doc::new();
		d.rule();
		assert_eq!(d.render(false), format!("{}\n", "\u{2500}".repeat(62)));
	}

	#[test]
	fn styling_policy() {
		assert!(styling_enabled(true, None, Some("xterm")));
		assert!(!styling_enabled(false, None, Some("xterm")));
		assert!(!styling_enabled(true, Some("1"), Some("xterm")));
		assert!(styling_enabled(true, Some(""), Some("xterm")));
		assert!(!styling_enabled(true, None, Some("dumb")));
		assert!(!styling_enabled(true, None, None));
	}
}
