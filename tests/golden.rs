//! Golden tests: the port output must equal the output of the original tool.
//! Each case in golden/ has <case>.args (one argument per line), .out, .err and .code.
//! Numbers are equal after the same rounding; a difference of one unit in the
//! last printed place is accepted (see golden/README.md).

use std::path::PathBuf;

use weibull_kit::cli::run;

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("golden")
}

fn read_text(path: &PathBuf) -> String {
    match std::fs::read_to_string(path) {
        Ok(text) => text.replace("\r\n", "\n"),
        Err(e) => panic!("cannot read {}: {}", path.display(), e),
    }
}

fn tokens(s: &str) -> Vec<&str> {
    s.split(|c: char| c.is_whitespace() || "{}[]:,\"()=".contains(c))
        .filter(|t| !t.is_empty())
        .collect()
}

/// Size of one unit in the last printed place of a number token.
fn last_unit(tok: &str) -> f64 {
    let lower = tok.to_ascii_lowercase();
    let (mant, exp) = match lower.split_once('e') {
        Some((m, e)) => (m.to_string(), e.parse::<i32>().unwrap_or(0)),
        None => (lower.clone(), 0),
    };
    let decimals = match mant.split_once('.') {
        Some((_, frac)) => frac.len() as i32,
        None => 0,
    };
    10f64.powi(exp - decimals)
}

fn same_token(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => {
            let unit = last_unit(a).max(last_unit(b));
            (x - y).abs() <= unit * 1.000001
        }
        _ => false,
    }
}

fn same_report(got: &str, want: &str) -> bool {
    let got = got.replace("\r\n", "\n");
    if got == want {
        return true;
    }
    let g = tokens(&got);
    let w = tokens(want);
    g.len() == w.len() && g.iter().zip(w.iter()).all(|(a, b)| same_token(a, b))
}

fn check(case: &str) {
    let dir = golden_dir();
    let args: Vec<String> = read_text(&dir.join(format!("{}.args", case)))
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| match l.strip_prefix("inputs/") {
            Some(rest) => dir.join("inputs").join(rest).to_string_lossy().into_owned(),
            None => l.to_string(),
        })
        .collect();
    let want_out = read_text(&dir.join(format!("{}.out", case)));
    let want_err = read_text(&dir.join(format!("{}.err", case)));
    let want_code: i32 = read_text(&dir.join(format!("{}.code", case)))
        .trim()
        .parse()
        .expect("exit code");
    let got = run(&args);
    assert_eq!(got.code, want_code, "case {}: exit code", case);
    assert!(
        same_report(&got.stdout, &want_out),
        "case {}: stdout differs\n--- got\n{}\n--- want\n{}",
        case,
        got.stdout,
        want_out
    );
    assert!(
        same_report(&got.stderr, &want_err),
        "case {}: stderr differs\n--- got\n{}\n--- want\n{}",
        case,
        got.stderr,
        want_err
    );
}

#[test]
fn tolerance_accepts_last_place_only() {
    assert!(same_token("4839", "4839"));
    assert!(same_token("2.58545", "2.58546"));
    assert!(!same_token("2.58545", "2.58547"));
    assert!(!same_token("4839", "4841"));
    assert!(!same_token("WB013", "WB014"));
}

#[test]
fn golden_bearings_text() {
    check("bearings_text");
}

#[test]
fn golden_bearings_json() {
    check("bearings_json");
}

#[test]
fn golden_exact_json() {
    check("exact_json");
}

#[test]
fn golden_exact_text() {
    check("exact_text");
}

#[test]
fn golden_tiny_json() {
    check("tiny_json");
}

#[test]
fn golden_tiny_mrr_y_text() {
    check("tiny_mrr_y_text");
}

#[test]
fn golden_fan_field_json() {
    check("fan_field_json");
}

#[test]
fn golden_mixed_mode_text() {
    check("mixed_mode_text");
}

#[test]
fn golden_mixed_mode_json() {
    check("mixed_mode_json");
}

#[test]
fn golden_bad_text() {
    check("bad_text");
}

#[test]
fn golden_bad_json() {
    check("bad_json");
}

#[test]
fn golden_steep_mle_json() {
    check("steep_mle_json");
}

#[test]
fn golden_steep_both_text() {
    check("steep_both_text");
}

#[test]
fn golden_one_failure_json() {
    check("one_failure_json");
}

#[test]
fn golden_empty_text() {
    check("empty_text");
}

#[test]
fn golden_missing_col_json() {
    check("missing_col_json");
}

#[test]
fn golden_missing_file_text() {
    check("missing_file_text");
}

#[test]
fn golden_bad_values_json() {
    check("bad_values_json");
}

#[test]
fn golden_quoted_crlf_text() {
    check("quoted_crlf_text");
}

#[test]
fn golden_calc_text() {
    check("calc_text");
}

#[test]
fn golden_calc_json() {
    check("calc_json");
}

#[test]
fn golden_calc_bad() {
    check("calc_bad");
}

#[test]
fn demo_equals_golden_fit_text() {
    let out = weibull_kit::cli::run_demo();
    assert_eq!(out.code, 0);
    let want = read_text(&golden_dir().join("bearings_text.out"));
    assert!(same_report(&out.stdout, &want), "demo output:\n{}", out.stdout);
}
