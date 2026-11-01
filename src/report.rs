//! Assemble the age, its uncertainty, and the text report
//! (docs/decisions/0010).
//!
//! Flow: birth pieces (POSIX) -> TAI -> mixture mean and variance -> subtract
//! from "now" in TAI -> combine independent standard uncertainties in
//! quadrature -> print each quantity to the number of digits its uncertainty
//! supports (GUM: two significant digits of the uncertainty).
//!
//! Floating point appears only for *derived* statistics (variances, ratios,
//! years); instants and the SI-second age itself stay exact integers.

use crate::birth::{Birth, ZoneSpec};
use crate::calendar;
use crate::civil::Naive;
use crate::clock::{Reading, Status};
use crate::error::{Error, Result};
use crate::measures::{self, Definition};
use crate::render::{dim, plain, Doc};
use crate::scale;
use crate::time::{Duration, Posix, Tai, NS_PER_S};
use crate::zone::{self, Model};
use std::fmt::Write;

pub struct Inputs<'a> {
	pub birth: &'a Birth,
	pub origin: String,
	pub now: Reading,
	pub measures: Vec<&'static Definition>,
	/// `None` means the machine's zone.
	pub cal_zone: Option<String>,
	pub budget: bool,
}

// ---------- number formatting (GUM) ----------

pub use crate::render::group_digits;

fn last_digit_exp(u: f64) -> i32 {
	u.log10().floor() as i32 - 1 // exponent of the last of two significant digits
}

/// `value +- u` with `u` at two significant digits and `value` cut to match.
pub fn fmt_pm(value: f64, u: f64) -> String {
	if !(u.is_finite() && u > 0.0) {
		return group_digits(&format!("{value}"));
	}
	let e = last_digit_exp(u);
	let scale = 10f64.powi(e);
	let (v, ur) = ((value / scale).round() * scale, (u / scale).round() * scale);
	if e >= 0 {
		format!(
			"{} \u{b1} {}",
			group_digits(&format!("{v:.0}")),
			group_digits(&format!("{ur:.0}"))
		)
	} else {
		let d = (-e) as usize;
		format!(
			"{} \u{b1} {}",
			group_digits(&format!("{v:.d$}")),
			group_digits(&format!("{ur:.d$}"))
		)
	}
}

/// A positive number to two significant digits (for printing an uncertainty alone).
pub fn sig2(x: f64) -> String {
	if !(x.is_finite() && x > 0.0) {
		return "0".into();
	}
	let e = last_digit_exp(x);
	let scale = 10f64.powi(e);
	let r = (x / scale).round() * scale;
	group_digits(&if e >= 0 {
		format!("{r:.0}")
	} else {
		format!("{r:.*}", (-e) as usize)
	})
}

/// Exact integer-nanosecond value printed as seconds, cut to the uncertainty.
pub fn fmt_ns_pm(value_ns: i128, u_ns: f64) -> String {
	if !(u_ns.is_finite() && u_ns > 0.0) {
		return fmt_ns_exact(value_ns);
	}
	let e = last_digit_exp(u_ns).max(0) as u32; // never finer than 1 ns
	let place = 10i128.pow(e);
	let v = (value_ns + place / 2).div_euclid(place) * place;
	let ur = (u_ns / place as f64).round() * place as f64;
	if e >= 9 {
		format!(
			"{} \u{b1} {}",
			group_digits(&(v / NS_PER_S).to_string()),
			group_digits(&format!("{:.0}", ur / 1e9))
		)
	} else {
		let d = (9 - e) as usize;
		let frac = v.rem_euclid(NS_PER_S) / place;
		format!(
			"{} \u{b1} {}",
			group_digits(&format!("{}.{:0d$}", v.div_euclid(NS_PER_S), frac)),
			group_digits(&format!("{:.d$}", ur / 1e9))
		)
	}
}

pub(crate) fn fmt_ns_exact(ns: i128) -> String {
	group_digits(&format!(
		"{}.{:09}",
		ns.div_euclid(NS_PER_S),
		ns.rem_euclid(NS_PER_S)
	))
}

fn utc_string(p: Posix) -> String {
	format!("{}Z", Naive::from_nanos(p.nanos()))
}

fn zone_label(z: &ZoneSpec) -> String {
	match z {
		ZoneSpec::Named(n) => n.clone(),
		ZoneSpec::Unknown => "unknown".into(),
		ZoneSpec::Offset(s) => {
			let (sign, a) = if *s < 0 { ('-', -s) } else { ('+', *s) };
			format!("{sign}{:02}:{:02}", a / 3600, a / 60 % 60)
		}
	}
}

// ---------- statistics ----------

/// Mean (exact, rounded to the nearest ns) and variance (ns^2) of a uniform
/// mixture over disjoint half-open pieces, weighted by width.
fn mixture(pieces: &[(i128, i128)]) -> (i128, f64) {
	let base = pieces[0].0;
	let total: i128 = pieces.iter().map(|(l, h)| h - l).sum();
	let num: i128 = pieces
		.iter()
		.map(|(l, h)| (h - l) * (l + h - 2 * base))
		.sum();
	let mean = base + (num + total).div_euclid(2 * total); // round half up
	let var = pieces
		.iter()
		.map(|(l, h)| {
			let w = (h - l) as f64;
			let mid = (l + h) as f64 / 2.0 - mean as f64;
			(w / total as f64) * (w * w / 12.0 + mid * mid)
		})
		.sum();
	(mean, var)
}

struct Term {
	name: &'static str,
	sigma_ns: Option<f64>,
	note: String,
	share: Option<f64>,
}

const CLOCK_UNBOUNDED: &str = "system clock: no bound, not included in \u{b1}";

/// Fraction of the combined variance carried by each term (`None` stays `None`).
fn variance_shares(sigmas: &[Option<f64>]) -> Vec<Option<f64>> {
	let total: f64 = sigmas.iter().flatten().map(|s| s * s).sum();
	if !(total.is_finite() && total > 0.0) {
		return vec![None; sigmas.len()];
	}
	sigmas.iter().map(|s| s.map(|s| s * s / total)).collect()
}

fn fmt_share(share: f64) -> String {
	let p = share * 100.0;
	if p == 0.0 {
		"0%".into()
	} else if p < 1.0 {
		"<1%".into()
	} else if p > 99.0 {
		">99%".into()
	} else {
		format!("{p:.0}%")
	}
}

/// The only place term text is built: `name σ s`, plus ` (share)` when known.
fn term_clause(t: &Term) -> String {
	let mut c = format!("{} {} s", t.name, sig2(t.sigma_ns.unwrap_or(0.0) / 1e9));
	if let Some(sh) = t.share {
		let _ = write!(c, " ({})", fmt_share(sh));
	}
	c
}

const STALE_WARNING: &str = "WARNING: the leap-second table is past its validity horizon; the age may be off by whole seconds.";

/// Terms with a standard uncertainty (or, in bounds-only mode, a half-width),
/// largest first. Shared by the audit chain and the headline.
fn ranked(terms: &[Term]) -> Vec<&Term> {
	let mut r: Vec<&Term> = terms.iter().filter(|t| t.sigma_ns.is_some()).collect();
	r.sort_by(|a, c| c.sigma_ns.partial_cmp(&a.sigma_ns).unwrap());
	r
}

/// Text after `dominant: ` in the headline. Never drops a caveat: an unbounded
/// clock is always named.
fn headline_dominant(terms: &[Term], bounds_only: bool) -> String {
	let ranked = ranked(terms);
	let positive = |t: &Term| t.sigma_ns.is_some_and(|s| s > 0.0);
	let mut clauses: Vec<String> = Vec::new();
	if bounds_only {
		clauses.extend(
			ranked
				.iter()
				.filter(|t| positive(t))
				.map(|t| term_clause(t)),
		);
	} else {
		let (shown, folded): (Vec<&Term>, Vec<&Term>) = ranked
			.iter()
			.partition(|t| t.share.is_some_and(|s| s >= 0.01));
		let sole_dominant =
			shown.len() == 1 && shown[0].share.map(fmt_share).as_deref() == Some(">99%");
		clauses.extend(shown.iter().map(|t| term_clause(t)));
		if !sole_dominant && folded.iter().any(|t| positive(t)) {
			clauses.push("rest <1%".into());
		}
	}
	let mut line = clauses.join(" \u{b7} ");
	if bounds_only {
		if !line.is_empty() {
			line.push(' ');
		}
		line.push_str("(bounds, no distribution)");
	}
	if terms.iter().any(|t| t.sigma_ns.is_none()) {
		if !line.is_empty() {
			line.push_str(" \u{b7} ");
		}
		line.push_str(CLOCK_UNBOUNDED);
	} else if line.is_empty() {
		line.push_str("none (no error term is above zero)");
	}
	line
}

pub struct Computed {
	pub age_mean: Duration,
	pub age_min: Duration,
	pub age_max: Duration,
	/// Combined standard uncertainty of the age, if a distribution is justified.
	pub sigma_ns: Option<f64>,
	pub doc: Doc,
}

pub fn run(inp: &Inputs) -> Result<Doc> {
	Ok(compute(inp)?.doc)
}

pub fn compute(inp: &Inputs) -> Result<Computed> {
	let b = inp.birth;
	let resolved = zone::resolve(b)?;
	let posix_pieces: Vec<(i128, i128)> = resolved
		.pieces
		.iter()
		.map(|(l, h)| (l.nanos(), h.nanos()))
		.collect();
	let tai_pieces = resolved
		.pieces
		.iter()
		.map(|(l, h)| Ok((scale::to_tai(*l)?.nanos(), scale::to_tai(*h)?.nanos())))
		.collect::<Result<Vec<_>>>()?;
	let (birth_mean_tai, birth_var) = mixture(&tai_pieces);
	let (birth_mean_posix, _) = mixture(&posix_pieces);
	let (hull_lo, hull_hi) = resolved.hull();
	let (lo_tai, hi_tai) = (scale::to_tai(hull_lo)?, scale::to_tai(hull_hi)?);

	let now_tai = scale::to_tai(inp.now.now)?;
	let age_mean = now_tai - Tai::from_nanos(birth_mean_tai);
	let (age_min, age_max) = (now_tai - hi_tai, now_tai - lo_tai);
	if age_min.as_nanos() < 0 {
		return Err(Error::new(format!(
			"the birth interval is not entirely in the past (latest possible birth {} is after now {}): \
             age would be negative",
			utc_string(hull_hi),
			utc_string(inp.now.now)
		)));
	}

	// Uncertainty terms. Independent, so they add in quadrature.
	let birth_sigma = (resolved.model == Model::Uniform).then(|| birth_var.sqrt());
	let half_width_ns = (age_max - age_min).as_nanos() as f64 / 2.0;
	let clock_sigma = match inp.now.status {
		Status::Synced { max_error } => Some(max_error.as_nanos() as f64 / 3f64.sqrt()),
		Status::Supplied => Some(0.0),
		Status::Unsynced | Status::Unknown => None,
	};
	let stale = scale::beyond_horizon(inp.now.now);
	let leap_sigma = if stale { 1e9 / 3f64.sqrt() } else { 0.0 };
	let mut terms = vec![
		Term {
			name: if birth_sigma.is_some() {
				"birth interval"
			} else {
				"birth zone unknown"
			},
			sigma_ns: birth_sigma.or(Some(half_width_ns)),
			note: match birth_sigma {
				Some(_) => "recorded precision, modelled uniform".into(),
				None => "bounds only: half-width of the hull is used for ranking".into(),
			},
			share: None,
		},
		Term {
			name: "system clock",
			sigma_ns: clock_sigma,
			note: match clock_sigma {
				Some(_) => "kernel maximum error / sqrt(3), or exact if supplied".into(),
				None => "unbounded: kernel gives no bound".into(),
			},
			share: None,
		},
		Term {
			name: "leap-second table",
			sigma_ns: Some(leap_sigma),
			note: if stale {
				"PAST VALIDITY HORIZON: a leap second may be missing (1 s bound)".into()
			} else {
				"exact within horizon".into()
			},
			share: None,
		},
	];
	if birth_sigma.is_some() {
		let shares = variance_shares(&terms.iter().map(|t| t.sigma_ns).collect::<Vec<_>>());
		for (t, sh) in terms.iter_mut().zip(shares) {
			t.share = sh;
		}
	}
	let sigma_ns = birth_sigma
		.map(|bs| (bs * bs + clock_sigma.unwrap_or(0.0).powi(2) + leap_sigma.powi(2)).sqrt());

	let sigma_s = sigma_ns.map(|s| s / 1e9);
	// calendar
	let tz = match &inp.cal_zone {
		Some(n) => calendar::zone_by_name(n)?,
		None => calendar::system_zone(),
	};
	let tz_label = inp
		.cal_zone
		.clone()
		.or_else(|| tz.iana_name().map(String::from))
		.unwrap_or_else(|| "the machine's local zone".into());
	let unit = calendar::honest_unit(sigma_s.unwrap_or(half_width_ns / 1e9));
	let cal = calendar::summarize(
		hull_lo,
		Posix::from_nanos(birth_mean_posix),
		Posix::from_nanos(hull_hi.nanos() - 1),
		inp.now.now,
		&tz,
		unit,
	)?;
	let age_line = match sigma_ns {
		Some(s) => format!("{} s", fmt_ns_pm(age_mean.as_nanos(), s)),
		None => format!(
			"between {} and {} s (bounds only)",
			fmt_ns_exact(age_min.as_nanos()),
			fmt_ns_exact(age_max.as_nanos())
		),
	};
	let mut doc = Doc::new();

	// headline
	doc.block("age", vec![plain(age_line.clone())]);
	let mut cal_line = format!(
		"{}   counted on the Gregorian calendar, in {}",
		cal.describe(),
		tz_label
	);
	if let calendar::YearsCertainty::EitherOf(a, b) = cal.years {
		let _ = write!(cal_line, "; years: {a} or {b}");
	}
	doc.cont(vec![plain(cal_line)]);
	doc.cont(vec![plain(format!(
		"dominant: {}",
		headline_dominant(&terms, birth_sigma.is_none())
	))]);
	if stale {
		doc.cont(vec![plain(STALE_WARNING)]);
	}
	doc.rule();

	// birth
	doc.block(
		"birth",
		vec![
			plain(b.raw.clone()),
			dim(format!("   [{}]", b.rounding_note())),
		],
	);
	doc.cont(vec![dim(format!("source: {}", inp.origin))]);
	doc.text(
		"",
		&format!(
			"wall clock [{}, {}) in zone {}",
			b.lo,
			b.hi,
			zone_label(&b.zone)
		),
	);
	doc.text(
		"",
		&format!(
			"instants (UTC) [{}, {})",
			utc_string(hull_lo),
			utc_string(hull_hi)
		),
	);
	let width_s = resolved.total_width_ns() as f64 / 1e9;
	doc.text(
		"",
		&match birth_sigma {
			Some(s) => format!(
				"model: uniform over {} piece(s), total width {} s, u = {} s",
				resolved.pieces.len(),
				trim_num(width_s),
				sig2(s / 1e9)
			),
			None => "model: bounds only; no distribution is justified".into(),
		},
	);
	for n in &resolved.notes {
		doc.cont(vec![dim(format!("note: {n}"))]);
	}

	// now
	let status = match inp.now.status {
		Status::Synced { max_error } => format!(
			"synced, kernel max error \u{b1}{} s",
			max_error.as_secs_f64()
		),
		Status::Unsynced => "UNSYNCED: kernel reports no time source; no error bound".into(),
		Status::Unknown => "sync state unknown; no error bound".into(),
		Status::Supplied => "supplied with --at-posix; not read from the clock".into(),
	};
	doc.block(
		"now",
		vec![
			plain(utc_string(inp.now.now)),
			dim(format!("   [{}]", status)),
		],
	);
	doc.text(
		"leap",
		&format!(
			"TAI-UTC = {} s now   ({})",
			scale::tai_minus_utc(inp.now.now)?,
			scale::SOURCE
		),
	);
	if stale {
		doc.text("", STALE_WARNING);
	}

	// age
	doc.text("age (SI)", &age_line);

	// dominant
	let mut dom = ranked(&terms)
		.iter()
		.map(|t| term_clause(t))
		.collect::<Vec<_>>()
		.join(" > ");
	if clock_sigma.is_none() {
		dom += "; ";
		dom += CLOCK_UNBOUNDED;
	}
	doc.text("dominant", &dom);

	// year definitions
	let mid_epoch = Posix::from_nanos((birth_mean_posix + inp.now.now.nanos()) / 2);
	if !inp.measures.is_empty() {
		let mut first = true;
		for d in &inp.measures {
			let l = d.length_seconds(mid_epoch);
			let v = d.count(age_mean, mid_epoch);
			let val = match sigma_s {
				Some(s) => fmt_pm(v, s / l),
				None => format!(
					"{} (bounds, no distribution)",
					fmt_pm(v, half_width_ns / 1e9 / l)
				),
			};
			let value = vec![plain(format!("{:<17}{} {}", d.name, val, d.unit))];
			if std::mem::take(&mut first) {
				doc.block("measures", value);
			} else {
				doc.cont(value);
			}
			doc.cont(vec![
				plain("  "),
				dim(format!("{} d; {}", trim_num(l / 86_400.0), d.provenance)),
			]);
		}
		let yrs: Vec<&&Definition> = inp.measures.iter().filter(|d| d.is_year()).collect();
		for (i, a) in yrs.iter().enumerate() {
			for c in &yrs[i + 1..] {
				let gap = measures::anniversary_gap_seconds(
					age_mean,
					a.length_seconds(mid_epoch),
					c.length_seconds(mid_epoch),
				);
				let verdict = match sigma_s {
					Some(s) if gap > 3.0 * s => format!(
						"{} sigma: resolvable",
						group_digits(&format!("{:.1}", gap / s))
					),
					Some(s) => format!(
						"{} sigma: not resolvable",
						group_digits(&format!("{:.1}", gap / s))
					),
					None if gap > (age_max - age_min).as_secs_f64() => {
						"exceeds the bounds: resolvable".into()
					}
					None => "within the bounds: not resolvable".into(),
				};
				doc.cont(vec![plain(format!(
					"  {} vs {}: anniversaries differ by {} s ({})",
					a.id,
					c.id,
					group_digits(&format!("{gap:.0}")),
					verdict
				))]);
			}
		}
	}

	doc.text(
		"calendar",
		&format!(
			"{}   in zone {}\n{}",
			cal.describe(),
			tz_label,
			cal.years_line()
		),
	);
	doc.text(
		"ut1",
		"not applied: this is a UTC-based age; |UT1-UTC| < 0.9 s by construction of UTC",
	);

	if inp.budget {
		let mut t = String::from("error budget (standard uncertainties):\n");
		for term in &terms {
			let v = term
				.sigma_ns
				.map(|s| format!("{} s", sig2(s / 1e9)))
				.unwrap_or_else(|| "unbounded".into());
			let sh = term.share.map(fmt_share).unwrap_or_else(|| "-".into());
			let _ = writeln!(t, "  {:<20}{:<14}{:<7}{}", term.name, v, sh, term.note);
		}
		t.push_str("  not modelled        minutes              which moment counts as 'birth' (first breath, delivery, ...)\n");
		t.push_str(
			"  not applied         < 0.9 s              UT1-UTC (rotation-based age needs IERS data)\n",
		);
		t.push_str(
			"  not applied         ~0.4 s/20 y          relativistic TCG-TT drift, only in a chosen frame",
		);
		doc.text("budget", &t);
	}
	Ok(Computed {
		age_mean,
		age_min,
		age_max,
		sigma_ns,
		doc,
	})
}

fn trim_num(d: f64) -> String {
	let s = format!("{d:.9}");
	group_digits(s.trim_end_matches('0').trim_end_matches('.'))
}

impl Birth {
	fn rounding_note(&self) -> String {
		let m = match self.rounding {
			crate::birth::Rounding::Nearest => "rounded: true time within half a unit",
			crate::birth::Rounding::Floor => "labels a span: true time within the unit",
		};
		format!(
			"{}{}",
			m,
			if self.rounding_explicit {
				", x-round explicit"
			} else {
				", default for this precision"
			}
		)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::render::strip_ansi;

	fn compute_with(birth: &str, status: Status) -> Computed {
		compute_at(birth, status, 1_793_456_878)
	}

	fn compute_at(birth: &str, status: Status, now_s: i128) -> Computed {
		let b = crate::birth::parse(birth).unwrap();
		compute(&Inputs {
			birth: &b,
			origin: "test".into(),
			now: Reading {
				now: Posix::from_nanos(now_s * NS_PER_S),
				status,
			},
			measures: measures::select("default").unwrap(),
			cal_zone: Some("UTC".into()),
			budget: true,
		})
		.unwrap()
	}

	#[test]
	fn styled_full_report_strips_to_plain() {
		let c = compute_with("1990-06-15T14:30[Pacific/Auckland]", Status::Supplied);
		let (styled, plain) = (c.doc.render(true), c.doc.render(false));
		assert_eq!(strip_ansi(&styled), plain);
		assert!(styled.contains('\x1b'));
		assert!(!plain.contains('\x1b'));
	}

	#[test]
	fn gum_digits_cut_the_value_to_the_uncertainty() {
		assert_eq!(
			fmt_pm(27.123_456_78, 0.000_033),
			"27.123457 \u{b1} 0.000033"
		);
		assert_eq!(fmt_pm(870_123_456.7, 1039.0), "870,123,500 \u{b1} 1,000");
		assert_eq!(fmt_pm(12.3456, 0.0), "12.3456");
		assert_eq!(sig2(1039.0), "1,000");
	}

	#[test]
	fn group_digits_boundaries() {
		for (i, o) in [
			("999", "999"),
			("1000", "1,000"),
			("1039", "1,039"),
			("1148071854", "1,148,071,854"),
			("-1234.5", "-1,234.5"),
			("13287.86868", "13,287.86868"),
			("0.00020", "0.00020"),
			("1148009238.000000000", "1,148,009,238.000000000"),
			("NaN", "NaN"),
			("inf", "inf"),
			("", ""),
		] {
			assert_eq!(group_digits(i), o, "input {i:?}");
		}
	}

	#[test]
	fn non_finite_fallback_is_grouped_too() {
		assert_eq!(fmt_pm(1234567.5, 0.0), "1,234,567.5");
		assert_eq!(trim_num(3600.0), "3,600");
	}

	#[test]
	fn exact_ns_formatting_keeps_integer_digits() {
		// 870 123 456.789 s +- 1039 s: round to hundreds of seconds, in integers.
		assert_eq!(
			fmt_ns_pm(870_123_456_789_000_000, 1.039e12),
			"870,123,500 \u{b1} 1,000"
		);
		// Sub-second uncertainty keeps ns-exact digits that f64 could not.
		assert_eq!(
			fmt_ns_pm(1_800_000_000_123_456_789, 2.9e-1 * 1e9),
			"1,800,000,000.12 \u{b1} 0.29"
		);
		assert_eq!(
			fmt_ns_exact(1_148_009_238_000_000_000),
			"1,148,009,238.000000000"
		);
	}

	#[test]
	fn shares_are_variance_fractions() {
		let got = variance_shares(&[Some(3.0), Some(4.0), None]);
		assert_eq!(got.len(), 3);
		assert!((got[0].unwrap() - 0.36).abs() < 1e-12);
		assert!((got[1].unwrap() - 0.64).abs() < 1e-12);
		assert_eq!(got[2], None);
		assert_eq!(variance_shares(&[Some(0.0), Some(0.0)]), [None, None]);
	}

	#[test]
	fn term_clause_has_a_share_only_when_present() {
		let mut t = Term {
			name: "birth interval",
			sigma_ns: Some(1.039e12),
			note: String::new(),
			share: None,
		};
		assert_eq!(term_clause(&t), "birth interval 1,000 s");
		t.share = Some(0.999);
		assert_eq!(term_clause(&t), "birth interval 1,000 s (>99%)");
	}

	#[test]
	fn share_text() {
		for (x, t) in [
			(0.0, "0%"),
			(0.004, "<1%"),
			(0.0099, "<1%"),
			(0.01, "1%"),
			(0.64, "64%"),
			(0.984, "98%"),
			(0.9901, ">99%"),
			(1.0, ">99%"),
		] {
			assert_eq!(fmt_share(x), t, "share {x}");
		}
	}

	fn mk(birth: &'static str, sigmas_s: [Option<f64>; 3], shares: bool) -> Vec<Term> {
		let names = [birth, "system clock", "leap-second table"];
		let sig: Vec<Option<f64>> = sigmas_s.iter().map(|s| s.map(|s| s * 1e9)).collect();
		let sh = if shares {
			variance_shares(&sig)
		} else {
			vec![None; 3]
		};
		(0..3)
			.map(|i| Term {
				name: names[i],
				sigma_ns: sig[i],
				note: String::new(),
				share: sh[i],
			})
			.collect()
	}

	#[test]
	fn headline_typical_case_is_one_short_clause() {
		let t = mk("birth interval", [Some(17.0), Some(0.002), Some(0.0)], true);
		assert_eq!(headline_dominant(&t, false), "birth interval 17 s (>99%)");
	}

	#[test]
	fn headline_ranks_by_sigma_with_shares() {
		let t = mk("birth interval", [Some(3.0), Some(4.0), Some(0.0)], true);
		assert_eq!(
			headline_dominant(&t, false),
			"system clock 4.0 s (64%) \u{b7} birth interval 3.0 s (36%)"
		);
	}

	#[test]
	fn headline_folds_small_terms() {
		let t = mk("birth interval", [Some(10.0), Some(3.0), Some(0.1)], true);
		assert_eq!(
			headline_dominant(&t, false),
			"birth interval 10 s (92%) \u{b7} system clock 3.0 s (8%) \u{b7} rest <1%"
		);
	}

	#[test]
	fn headline_names_an_unbounded_clock() {
		let t = mk("birth interval", [Some(17.0), None, Some(0.0)], true);
		let h = headline_dominant(&t, false);
		assert!(h.starts_with("birth interval 17 s (>99%)"), "{h}");
		assert!(h.ends_with(CLOCK_UNBOUNDED), "{h}");
	}

	#[test]
	fn headline_bounds_only_has_no_shares() {
		let t = mk(
			"birth zone unknown",
			[Some(49_000.0), Some(0.0), Some(0.0)],
			false,
		);
		let h = headline_dominant(&t, true);
		assert!(h.contains("birth zone unknown"), "{h}");
		assert!(h.contains("bounds") && !h.contains('%'), "{h}");
		assert!(!h.contains("system clock"), "zero terms are dropped: {h}");
		assert!(h.ends_with("(bounds, no distribution)"), "{h}");
	}

	#[test]
	fn unsynced_clock_reaches_the_headline() {
		let c = compute_with("1990-06-15T14[Z]", Status::Unsynced);
		let text = c.doc.render(false);
		let lines: Vec<&str> = text.lines().collect();
		assert!(lines[0].contains('\u{b1}'), "{text}");
		assert!(
			lines[..4]
				.iter()
				.any(|l| l.contains("no bound, not included in")),
			"{text}"
		);
	}

	#[test]
	fn bounds_only_unsynced_stale_keeps_all_three_caveats() {
		let c = compute_at("1990-06-15T14[unknown]", Status::Unsynced, 1_860_000_000);
		let text = c.doc.render(false);
		let (head, audit) = text.split_once('\u{2500}').unwrap();
		assert!(head.contains("(bounds only)"), "{text}");
		assert!(head.contains("no bound, not included in"), "{text}");
		assert!(head.contains("WARNING"), "{text}");
		let hd = head.lines().find(|l| l.contains("dominant:")).unwrap();
		assert!(
			hd.ends_with(&format!(
				"(bounds, no distribution) \u{b7} {CLOCK_UNBOUNDED}"
			)),
			"{hd}"
		);
		let ad = audit.lines().find(|l| l.starts_with("dominant ")).unwrap();
		assert!(ad.ends_with(CLOCK_UNBOUNDED), "{ad}");
	}

	#[test]
	fn mixture_of_one_piece_is_uniform() {
		let (mean, var) = mixture(&[(0, 3_600_000_000_000)]);
		assert_eq!(mean, 1_800_000_000_000);
		// variance of uniform of width w is w^2/12; sigma = 1039.2 s for w = 3600 s
		assert!(((var.sqrt() / 1e9) - 1039.23).abs() < 0.01);
	}

	#[test]
	fn mixture_of_two_pieces_accounts_for_their_separation() {
		let (mean, var) = mixture(&[(0, 10), (100, 110)]);
		assert_eq!(mean, 55);
		let single = 100.0 / 12.0;
		assert!(var > single * 100.0, "separation inflates variance");
	}
}
