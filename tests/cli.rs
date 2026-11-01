//! Black-box tests of the binary. `--at-posix` pins "now" so outputs are exact.

use std::process::{Command, Output};

fn age(args: &[&str]) -> Output {
	Command::new(env!("CARGO_BIN_EXE_age"))
		.args(args)
		.env_remove("AGE_BIRTH")
		.env("HOME", "/nonexistent")
		.env_remove("XDG_CONFIG_HOME")
		.output()
		.unwrap()
}
fn out(o: &Output) -> String {
	String::from_utf8_lossy(&o.stdout).into_owned()
}
fn err(o: &Output) -> String {
	String::from_utf8_lossy(&o.stderr).into_owned()
}

const NOW: &str = "1793456878"; // 2026-10-31T14:27:58Z

#[test]
fn help_exits_zero_and_documents_the_syntax() {
	let o = age(&["--help"]);
	assert!(o.status.success());
	assert!(out(&o).contains("BIRTH SYNTAX") && out(&o).contains("x-round"));
}

#[test]
fn usage_errors_exit_two() {
	assert_eq!(age(&["--nope"]).status.code(), Some(2));
	assert_eq!(age(&["--measures"]).status.code(), Some(2));
	assert_eq!(age(&["a", "b"]).status.code(), Some(2));
}

#[test]
fn missing_zone_is_refused_with_advice() {
	let o = age(&["1999-03-14T09", "--at-posix", NOW]);
	assert_eq!(o.status.code(), Some(1));
	assert!(err(&o).contains("no zone"));
}

#[test]
fn no_birth_anywhere_says_how_to_configure() {
	let o = age(&["--at-posix", NOW]);
	assert_eq!(o.status.code(), Some(1));
	assert!(err(&o).contains("AGE_BIRTH"));
}

/// Independent check: Python's datetime says 2026-10-31T14:27:58 minus
/// 1990-06-15T11:00:00 is 1_148_009_278 s; TAI-UTC grew from 25 to 37 s between
/// the two dates, so the SI-second age is 1_148_009_290 s, which prints
/// rounded to the hundreds because u = 1039 s.
#[test]
fn age_matches_an_independent_calculation_and_leap_seconds() {
	let o = age(&[
		"1990-06-15T14[Europe/Helsinki]",
		"--at-posix",
		NOW,
		"--cal-zone",
		"UTC",
	]);
	assert!(o.status.success(), "{}", err(&o));
	let s = out(&o);
	assert!(s.contains("age (SI)  1,148,009,300 \u{b1} 1,000 s"), "{s}");
	assert!(s.contains("TAI-UTC = 37 s"));
	assert!(s.contains("birth interval 1,000 s (>99%)"));
}

#[test]
fn zone_is_data_the_same_wall_clock_in_another_zone_is_another_age() {
	let a = out(&age(&[
		"1990-06-15T14[Europe/Helsinki]",
		"--at-posix",
		NOW,
		"--cal-zone",
		"UTC",
	]));
	let b = out(&age(&[
		"1990-06-15T14[Pacific/Honolulu]",
		"--at-posix",
		NOW,
		"--cal-zone",
		"UTC",
	]));
	assert_ne!(
		a.lines().find(|l| l.starts_with("age (SI)")),
		b.lines().find(|l| l.starts_with("age (SI)"))
	);
}

#[test]
fn unknown_zone_gives_bounds_and_no_sigma() {
	let s = out(&age(&[
		"1990-06-15T14[unknown]",
		"--at-posix",
		NOW,
		"--cal-zone",
		"UTC",
	]));
	assert!(s.contains("bounds only"), "{s}");
	assert!(s.contains("birth zone unknown"), "{s}");
	assert!(
		!s.contains("sigma"),
		"no sigma claims without a distribution: {s}"
	);
}

#[test]
fn fold_is_flagged() {
	let s = out(&age(&[
		"2026-10-25T03[Europe/Helsinki]",
		"--at-posix",
		NOW,
		"--cal-zone",
		"UTC",
	]));
	assert!(s.contains("note: fold"), "{s}");
	assert!(s.contains("2 piece(s)"), "{s}");
}

#[test]
fn fold_and_gap_notes_group_their_numbers() {
	let fold = out(&age(&["2026-10-25T03[Europe/Helsinki]", "--at-posix", NOW]));
	assert!(fold.contains("5,400 s > recorded 3,600 s"), "{fold}");
	let gap = out(&age(&["2026-03-29T03[Europe/Helsinki]", "--at-posix", NOW]));
	assert!(gap.contains("from 3,600 s to 1,800 s"), "{gap}");
}

#[test]
fn birth_in_the_future_is_an_error() {
	let o = age(&["2030[Z]", "--at-posix", NOW]);
	assert_eq!(o.status.code(), Some(1));
	assert!(err(&o).contains("negative"));
}

#[test]
fn pre_1972_is_refused() {
	let o = age(&["1960-01-01[Z]", "--at-posix", NOW]);
	assert_eq!(o.status.code(), Some(1));
	assert!(err(&o).contains("rubber"));
}

#[test]
fn stale_leap_table_is_flagged_not_hidden() {
	let s = out(&age(&[
		"1990-06-15T14[Z]",
		"--at-posix",
		"1860000000",
		"--cal-zone",
		"UTC",
	]));
	assert!(
		s.contains("WARNING") && s.contains("validity horizon"),
		"{s}"
	);
}

#[test]
fn measures_can_be_selected_and_pairs_are_compared() {
	let s = out(&age(&[
		"1990-06-15T14[Z]",
		"--at-posix",
		NOW,
		"--cal-zone",
		"UTC",
		"--measures",
		"gregorian,julian",
	]));
	assert!(s.contains("Gregorian year") && s.contains("Julian year") && !s.contains("tropical"));
	assert!(s.contains("gregorian vs julian") && s.contains("resolvable"));
}

#[test]
fn env_and_file_defaults_follow_precedence() {
	let dir = std::env::temp_dir().join(format!("age-test-{}", std::process::id()));
	std::fs::create_dir_all(dir.join("age")).unwrap();
	std::fs::write(dir.join("age/birth"), "# my birth\n1990-06-15T14[Z]\n").unwrap();
	let run = |env_birth: Option<&str>, arg: Option<&str>| {
		let mut c = Command::new(env!("CARGO_BIN_EXE_age"));
		c.env_remove("AGE_BIRTH")
			.env("XDG_CONFIG_HOME", &dir)
			.args(["--at-posix", NOW, "--cal-zone", "UTC"]);
		if let Some(e) = env_birth {
			c.env("AGE_BIRTH", e);
		}
		if let Some(a) = arg {
			c.arg(a);
		}
		out(&c.output().unwrap())
	};
	assert!(run(None, None).contains("source: file"));
	assert!(run(Some("1991[Z]"), None).contains("source: $AGE_BIRTH"));
	assert!(run(Some("1991[Z]"), Some("1992[Z]")).contains("source: command-line argument"));
	let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn piped_output_has_no_escape_sequences() {
	let o = age(&["1990-06-15T14[Z]", "--at-posix", NOW, "--cal-zone", "UTC"]);
	assert!(o.status.success());
	assert!(!out(&o).contains('\x1b'));
}

#[test]
fn audit_dominant_line_has_shares() {
	let s = out(&age(&[
		"1990-06-15T14[Europe/Helsinki]",
		"--at-posix",
		NOW,
		"--cal-zone",
		"UTC",
	]));
	let line = s.lines().find(|l| l.starts_with("dominant")).expect(&s);
	assert!(line.contains("birth interval 1,000 s (>99%) >"), "{line}");
}

#[test]
fn budget_has_a_share_column() {
	let s = out(&age(&[
		"1990-06-15T14[Europe/Helsinki]",
		"--at-posix",
		NOW,
		"--cal-zone",
		"UTC",
		"--budget",
	]));
	let row = s
		.lines()
		.find(|l| l.trim().starts_with("birth interval"))
		.expect(&s);
	assert!(row.contains(">99%"), "{row}");
	let s = out(&age(&[
		"1990-06-15T14[unknown]",
		"--at-posix",
		NOW,
		"--cal-zone",
		"UTC",
		"--budget",
	]));
	let row = s
		.lines()
		.find(|l| l.contains("birth zone unknown"))
		.expect(&s);
	assert!(!row.contains('%'), "{row}");
}

fn helsinki() -> String {
	out(&age(&[
		"1990-06-15T14[Europe/Helsinki]",
		"--at-posix",
		NOW,
		"--cal-zone",
		"UTC",
	]))
}

#[test]
fn headline_comes_first() {
	let s = helsinki();
	let l: Vec<&str> = s.lines().collect();
	assert!(
		l[0].starts_with("age ") && l[0].contains("1,148,009,300 \u{b1} 1,000 s"),
		"{s}"
	);
	assert!(l[1].contains("Gregorian calendar"), "{s}");
	assert!(
		l[2]
			.trim()
			.starts_with("dominant: birth interval 1,000 s (>99%)"),
		"{s}"
	);
	assert!(
		l[3].chars().all(|c| c == '\u{2500}') && !l[3].is_empty(),
		"{s}"
	);
}

#[test]
fn headline_age_equals_audit_age() {
	let s = helsinki();
	let first = s.lines().next().unwrap();
	let audit = s.lines().find(|l| l.starts_with("age (SI)")).expect(&s);
	assert_eq!(&first[10..], &audit[10..], "{s}");
}

#[test]
fn straddle_reaches_the_headline() {
	let s = out(&age(&[
		"1999-03-14T00[Z]",
		"--at-posix",
		"1773446400",
		"--cal-zone",
		"UTC",
	]));
	assert!(s.lines().nth(1).unwrap().contains("26 or 27"), "{s}");
}

#[test]
fn bounds_only_headline() {
	let s = out(&age(&[
		"1990-06-15T14[unknown]",
		"--at-posix",
		NOW,
		"--cal-zone",
		"UTC",
	]));
	let l: Vec<&str> = s.lines().collect();
	assert!(
		l[0].contains("between") && l[0].contains("bounds only"),
		"{s}"
	);
	assert!(
		l[2].contains("birth zone unknown") && !l[2].contains('%'),
		"{s}"
	);
	assert!(!s.contains("sigma"), "{s}");
}

#[test]
fn stale_warning_is_in_the_headline() {
	let s = out(&age(&[
		"1990-06-15T14[Z]",
		"--at-posix",
		"1860000000",
		"--cal-zone",
		"UTC",
	]));
	let l: Vec<&str> = s.lines().collect();
	let w = l.iter().position(|x| x.contains("WARNING")).expect(&s);
	let r = l
		.iter()
		.position(|x| !x.is_empty() && x.chars().all(|c| c == '\u{2500}'))
		.expect(&s);
	assert!(w < r, "{s}");
}

fn measures_out(extra: &[&str]) -> String {
	let mut a = vec!["1990-06-15T14[Z]", "--at-posix", NOW, "--cal-zone", "UTC"];
	a.extend_from_slice(extra);
	out(&age(&a))
}

#[test]
fn measures_value_lines_carry_no_provenance() {
	let s = measures_out(&["--measures", "gregorian,julian"]);
	let l = s.lines().find(|l| l.contains("Gregorian year")).unwrap();
	assert!(!l.contains('['), "{l}");
}

#[test]
fn measures_provenance_follows_its_value() {
	let s = measures_out(&["--measures", "gregorian,julian"]);
	let lines: Vec<&str> = s.lines().collect();
	let next = |name: &str| {
		let i = lines.iter().position(|l| l.contains(name)).unwrap();
		lines[i + 1]
	};
	assert!(next("Gregorian year").contains("365.2425 d; exact: calendar rule"));
	assert!(next("Julian year").contains("365.25 d; exact"));
}

#[test]
fn si_day_value_is_grouped() {
	let s = measures_out(&["--measures", "si-day"]);
	assert!(s.lines().any(|l| l.contains("13,287.")), "{s}");
}

#[test]
fn anniversary_pair_gap_is_grouped() {
	let s = measures_out(&["--measures", "all"]);
	assert!(
		s.contains("gregorian vs julian: anniversaries differ by 23,573 s"),
		"{s}"
	);
}
