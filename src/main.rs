//! Command-line front end. All logic lives in the library; this file only
//! parses arguments, reads the environment and file system, and sets the exit
//! status (docs/decisions/0010).

use age::birth;
use age::clock;
use age::config;
use age::error::{Error, Result};
use age::measures;
use age::render::{self, Doc};
use age::report::{self, Inputs};
use age::time::{Posix, NS_PER_S};
use std::io::IsTerminal;
use std::process::ExitCode;

const HELP: &str = "\
age: report an age in SI seconds with an honest uncertainty

USAGE
    age [OPTIONS] [BIRTH]

ARGS
    BIRTH             Birth time: an ISO 8601 partial timestamp, then the zone it
                      was recorded in. If omitted, the default is read from
                      $AGE_BIRTH, then from $XDG_CONFIG_HOME/age/birth
                      (or ~/.config/age/birth): the first non-comment line.

OPTIONS
    --measures LIST   Year definitions to show: 'default', 'all', or a comma list of
                      gregorian, julian, tropical, sidereal, anomalistic, si-day
    --cal-zone ZONE   IANA zone in which the calendar age is read
                      (default: this machine's zone; it is always printed)
    --at-posix SECS   Evaluate at this POSIX time (seconds, optional fraction)
                      instead of reading the clock. Reproducible.
    --budget          Also print the full error budget
    -h, --help        Show this help
    -V, --version     Show the version

BIRTH SYNTAX
    YYYY[-MM[-DD[THH[:MM[:SS[.f]]]]]][/END][ZONE][ROUNDING]

    The finest field present sets the precision. ZONE is mandatory:
        [Europe/Helsinki]   an IANA name (historical rules apply)
        [+02:00] or [Z]     a fixed offset
        [unknown]           zone not known: bounds only, 26 h wider
    ROUNDING is optional:
        [x-round=nearest]   the record was rounded: true time within half a unit
                            (default for hour or finer)
        [x-round=floor]     the record labels a span: true time within the unit
                            (default for day or coarser)
    A/B gives a range: from the start of A to the end of B.

EXAMPLES (placeholder births, not real data)
    age '1990-06-15T14[Europe/Helsinki]'
    age '1990-06-15[America/New_York]' --measures all
    age '1990-06-15T06/1990-06-15T12[Asia/Tokyo]' --cal-zone Europe/Paris

EXIT STATUS
    0  report printed
    1  no honest answer possible (bad zone, birth in the future, pre-1972, ...)
    2  usage error

Design rationale: docs/README.md and docs/decisions/ in the source tree.
";

struct Cli {
	birth: Option<String>,
	measures: String,
	cal_zone: Option<String>,
	at_posix: Option<String>,
	budget: bool,
}

enum Parsed {
	Run(Cli),
	Help,
	Version,
}

fn take(
	flag: &str,
	args: &mut impl Iterator<Item = String>,
) -> std::result::Result<String, String> {
	args.next().ok_or_else(|| format!("{flag} needs a value"))
}

fn parse_args(mut args: impl Iterator<Item = String>) -> std::result::Result<Parsed, String> {
	let mut cli = Cli {
		birth: None,
		measures: "default".into(),
		cal_zone: None,
		at_posix: None,
		budget: false,
	};
	while let Some(a) = args.next() {
		match a.as_str() {
			"-h" | "--help" => return Ok(Parsed::Help),
			"-V" | "--version" => return Ok(Parsed::Version),
			"--budget" => cli.budget = true,
			"--measures" => cli.measures = take("--measures", &mut args)?,
			"--cal-zone" => cli.cal_zone = Some(take("--cal-zone", &mut args)?),
			"--at-posix" => cli.at_posix = Some(take("--at-posix", &mut args)?),
			f if f.starts_with("--") => return Err(format!("unknown option '{f}'")),
			_ if cli.birth.is_none() => cli.birth = Some(a),
			_ => {
				return Err(format!(
					"unexpected extra argument '{a}' (quote the birth string if it contains spaces)"
				))
			}
		}
	}
	Ok(Parsed::Run(cli))
}

/// `SECONDS[.fraction]` (up to 9 fractional digits) to a POSIX label.
fn parse_posix(s: &str) -> Result<Posix> {
	let bad = || {
		Error::new(format!(
			"--at-posix expects seconds like 1700000000 or 1700000000.5, got '{s}'"
		))
	};
	let (int, frac) = s.split_once('.').unwrap_or((s, ""));
	if int.is_empty()
		|| !int.bytes().all(|b| b.is_ascii_digit())
		|| frac.len() > 9
		|| !frac.bytes().all(|b| b.is_ascii_digit())
	{
		return Err(bad());
	}
	let secs: i128 = int.parse().map_err(|_| bad())?;
	let ns: i128 = if frac.is_empty() {
		0
	} else {
		format!("{frac:0<9}").parse().map_err(|_| bad())?
	};
	Ok(Posix::from_nanos(secs * NS_PER_S + ns))
}

fn real_main(cli: Cli) -> Result<Doc> {
	let env = |k: &str| std::env::var(k).ok();
	let read = |p: &std::path::PathBuf| std::fs::read_to_string(p).ok();
	let source = config::resolve(cli.birth.as_deref(), &env, &read)?;
	let birth = birth::parse(&source.value)?;
	let now = match &cli.at_posix {
		Some(s) => clock::supplied(parse_posix(s)?),
		None => clock::read()?,
	};
	let inputs = Inputs {
		birth: &birth,
		origin: source.origin,
		now,
		measures: measures::select(&cli.measures)?,
		cal_zone: cli.cal_zone,
		budget: cli.budget,
	};
	report::run(&inputs)
}

fn main() -> ExitCode {
	match parse_args(std::env::args().skip(1)) {
		Ok(Parsed::Help) => {
			print!("{HELP}");
			ExitCode::SUCCESS
		}
		Ok(Parsed::Version) => {
			println!("age {}", env!("CARGO_PKG_VERSION"));
			ExitCode::SUCCESS
		}
		Ok(Parsed::Run(cli)) => match real_main(cli) {
			Ok(doc) => {
				let env = |k: &str| std::env::var(k).ok();
				// A non-UTF-8 NO_COLOR is still set and non-empty: disable styling.
				let no_color =
					std::env::var_os("NO_COLOR").map(|v| v.into_string().unwrap_or_else(|_| "1".into()));
				let styled = render::styling_enabled(
					std::io::stdout().is_terminal(),
					no_color.as_deref(),
					env("TERM").as_deref(),
				);
				print!("{}", doc.render(styled));
				ExitCode::SUCCESS
			}
			Err(e) => {
				eprintln!("age: {e}");
				ExitCode::from(1)
			}
		},
		Err(msg) => {
			eprintln!("age: {msg}\nTry 'age --help'.");
			ExitCode::from(2)
		}
	}
}
