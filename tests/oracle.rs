//! Compare our leap-second handling against ERFA/SOFA (via astropy), using the
//! committed golden file produced by `uv run tests/oracle/gen.py`.
//! No Python is needed to run this test (docs/decisions/0006).

use age::scale;
use age::time::{Posix, NS_PER_S};

const GOLDEN: &str = include_str!("golden/oracle.tsv");

fn posix(s: &str) -> Posix {
    Posix::from_nanos(s.parse::<i128>().unwrap() * NS_PER_S)
}

#[test]
fn tai_minus_utc_matches_erfa_at_every_sampled_instant() {
    let mut n = 0;
    for line in GOLDEN.lines().filter(|l| l.starts_with("dat\t")) {
        let f: Vec<&str> = line.split('\t').collect();
        let want: i64 = f[2].parse().unwrap();
        assert_eq!(scale::tai_minus_utc(posix(f[1])).unwrap(), want, "posix {}", f[1]);
        n += 1;
    }
    assert!(n > 400, "golden file should contain many dat rows, found {n}");
}

#[test]
fn elapsed_si_seconds_match_astropy_including_across_leap_seconds() {
    let mut n = 0;
    let mut across = 0;
    for line in GOLDEN.lines().filter(|l| l.starts_with("elapsed\t")) {
        let f: Vec<&str> = line.split('\t').collect();
        let (a, b) = (posix(f[1]), posix(f[2]));
        let want: f64 = f[3].parse().unwrap();
        let got = (scale::to_tai(b).unwrap() - scale::to_tai(a).unwrap()).as_secs_f64();
        assert!((got - want).abs() < 1e-6, "{} -> {}: ours {got}, astropy {want}", f[1], f[2]);
        if (got - (b.nanos() - a.nanos()) as f64 / 1e9).abs() > 0.5 {
            across += 1; // POSIX difference and SI difference disagree: a leap second lies between
        }
        n += 1;
    }
    assert!(n > 300 && across > 50, "need coverage of leap-second-spanning pairs: {n} rows, {across} spanning");
}
