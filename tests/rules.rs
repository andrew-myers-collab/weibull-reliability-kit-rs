//! Rule and formula tests. Expected values come from the README and tests of the original.

use weibull_kit::data::{check_fit_possible, parse_records, read_csv, sort_records, Finding, Record};
use weibull_kit::fmt::{g_label, py_repr, round6, sig4, to_json, Json};
use weibull_kit::life::{b_life, hazard, mean_life, reliability, unreliability};
use weibull_kit::mle::{fit_mle, log_likelihood, profile_g};
use weibull_kit::mrr::{fit_mrr, Axis};
use weibull_kit::ranks::{adjusted_ranks, bernard, median_ranks};
use weibull_kit::report::{analyze, Method};

fn sample(name: &str) -> String {
    format!("{}/samples/{}", env!("CARGO_MANIFEST_DIR"), name)
}

fn load(name: &str) -> Vec<Record> {
    match read_csv(&sample(name)) {
        Ok(r) => r,
        Err(e) => panic!("cannot read sample {}: {:?}", name, e),
    }
}

/// Sorted records from (time, failed) pairs.
fn recs(pairs: &[(f64, bool)]) -> Vec<Record> {
    let mut out: Vec<Record> = pairs.iter().map(|&(t, f)| Record::new(t, f)).collect();
    sort_records(&mut out);
    out
}

/// Failures 100 F, 150 S, 200 F, 250 S, 300 F.
fn johnson() -> Vec<Record> {
    recs(&[(100.0, true), (150.0, false), (200.0, true), (250.0, false), (300.0, true)])
}

fn tiny() -> Vec<Record> {
    recs(&[(100.0, true), (200.0, true), (300.0, true), (400.0, true), (500.0, true)])
}

/// Failures that sit exactly on a Weibull line at Bernard ranks.
fn on_line(beta: f64, eta: f64) -> Vec<Record> {
    let n = 10;
    let pairs: Vec<(f64, bool)> = (1..=n)
        .map(|i| {
            let f = (i as f64 - 0.3) / (n as f64 + 0.4);
            (eta * (-(1.0 - f).ln()).powf(1.0 / beta), true)
        })
        .collect();
    recs(&pairs)
}

fn ids(findings: &[Finding]) -> Vec<String> {
    findings.iter().map(|f| f.id.clone()).collect()
}

fn findings(records: &[Record], method: Method) -> Vec<Finding> {
    analyze(records, method, Axis::X).1
}

fn has(findings: &[Finding], id: &str) -> bool {
    findings.iter().any(|f| f.id == id)
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs()
}

// ---- data and ranks ----

#[test]
fn johnson_ranks_and_bernard() {
    let r = johnson();
    let j: Vec<f64> = adjusted_ranks(&r).iter().map(|p| p.1).collect();
    assert_eq!(j.len(), 3);
    assert!(close(j[0], 1.0, 1e-12) && close(j[1], 2.25, 1e-12) && close(j[2], 4.125, 1e-12));
    let f: Vec<f64> = median_ranks(&r).iter().map(|p| p.1).collect();
    assert!(close(f[0], 0.12963, 1e-5) && close(f[1], 0.36111, 1e-5) && close(f[2], 0.70833, 1e-5));
    assert!(close(bernard(1.0, 5), 0.7 / 5.4, 1e-15));
}

#[test]
fn ties_put_failure_before_suspension() {
    let r = recs(&[(100.0, false), (100.0, true), (50.0, false)]);
    assert_eq!(r[0], Record::new(50.0, false));
    assert_eq!(r[1], Record::new(100.0, true));
    assert_eq!(r[2], Record::new(100.0, false));
}

#[test]
fn counts_expand_and_status_any_case() {
    let r = parse_records("unit_id,time,status,count\nDEMO-1,100,f,3\nDEMO-2,50,s,\n").expect("records");
    assert_eq!(r.len(), 4);
    assert_eq!(r.iter().filter(|x| x.failed).count(), 3);
    assert_eq!(r[0], Record::new(50.0, false));
}

#[test]
fn crlf_reads_the_same_as_lf() {
    let lf = "unit_id,time,status\nA,100,F\nB,\"200\",S\n";
    let crlf = lf.replace('\n', "\r\n");
    assert_eq!(parse_records(lf), parse_records(&crlf));
}

// ---- WB001, WB002, WB003 ----

#[test]
fn wb001_fires_on_bad_status_and_missing_column() {
    let e = parse_records("unit_id,time,status\nA,100,X\n").unwrap_err();
    assert_eq!(ids(&e), vec!["WB001"]);
    assert_eq!(e[0].message, "line 2: status 'X' is not F or S");
    let e = parse_records("unit_id,time\nA,100\n").unwrap_err();
    assert_eq!(e[0].message, "missing column(s): status");
}

#[test]
fn wb001_does_not_fire_on_good_file() {
    assert!(parse_records("unit_id,time,status\nA,100,F\nB,200,S\n").is_ok());
}

#[test]
fn wb002_fires_on_zero_time_and_zero_count() {
    let e = parse_records("unit_id,time,status,count\nA,0,F,\nB,100,F,0\n").unwrap_err();
    assert_eq!(ids(&e), vec!["WB002", "WB002"]);
    assert_eq!(e[0].message, "line 2: time must be > 0");
    assert_eq!(e[1].message, "line 3: count must be >= 1");
}

#[test]
fn wb003_fires_on_one_failure_and_equal_times() {
    let one = recs(&[(100.0, true), (200.0, false)]);
    assert_eq!(check_fit_possible(&one).map(|f| f.id), Some("WB003".to_string()));
    assert!(fit_mrr(&one, Axis::X).is_err());
    let same = recs(&[(100.0, true), (100.0, true), (300.0, false)]);
    assert_eq!(check_fit_possible(&same).map(|f| f.message), Some("all failures at one time; no fit".to_string()));
    assert!(fit_mrr(&same, Axis::X).is_err());
    assert!(check_fit_possible(&tiny()).is_none());
}

// ---- MRR ----

#[test]
fn mrr_exact_recovery() {
    let fit = fit_mrr(&load("exact.csv"), Axis::X).expect("fit");
    assert!(rel(fit.beta, 2.0) < 1e-3);
    assert!(rel(fit.eta, 1000.0) < 1e-3);
    assert!(fit.r2 > 0.99999);
}

#[test]
fn mrr_tiny_on_x_and_y() {
    let x = fit_mrr(&tiny(), Axis::X).expect("fit");
    assert!(close(x.beta, 1.6409, 5e-5) && close(x.eta, 351.36, 5e-3) && close(x.r2, 0.98978, 5e-6));
    let y = fit_mrr(&tiny(), Axis::Y).expect("fit");
    assert!(close(y.beta, 1.6242, 5e-5) && close(y.eta, 352.45, 5e-3));
}

#[test]
fn mrr_johnson() {
    let fit = fit_mrr(&johnson(), Axis::X).expect("fit");
    assert!(close(fit.beta, 1.9782, 5e-5) && close(fit.eta, 280.13, 5e-3));
}

// ---- MLE and WB004 ----

#[test]
fn mle_tiny_and_johnson() {
    let t = fit_mle(&tiny()).expect("fit");
    assert!(rel(t.beta, 2.2938) < 1e-3 && rel(t.eta, 339.43) < 1e-3);
    let j = fit_mle(&johnson()).expect("fit");
    assert!(rel(j.beta, 3.0320) < 1e-3 && rel(j.eta, 263.56) < 1e-3);
}

#[test]
fn mle_profile_root_is_zero() {
    for r in [tiny(), johnson()].iter() {
        let fit = fit_mle(r).expect("fit");
        assert!(profile_g(fit.beta, r).abs() < 1e-8);
    }
}

#[test]
fn mle_large_times_do_not_overflow() {
    let big = recs(&[(1e9, true), (2e9, true), (3e9, true), (4e9, true), (5e9, true)]);
    let fit = fit_mle(&big).expect("fit");
    assert!(rel(fit.beta, 2.2938) < 1e-3);
    assert!(rel(fit.eta, 339.43e7) < 1e-3);
    assert!(fit.log_likelihood.is_finite());
}

#[test]
fn mle_is_a_maximum() {
    let r = johnson();
    let fit = fit_mle(&r).expect("fit");
    let ll = log_likelihood(fit.beta, fit.eta, &r);
    assert!(ll.is_finite());
    assert!(close(ll, fit.log_likelihood, 1e-9));
    assert!(ll > log_likelihood(fit.beta * 1.05, fit.eta, &r));
}

#[test]
fn wb004_fires_when_no_root() {
    assert!(fit_mle(&recs(&[(1000.0, true), (1001.0, true)])).is_none());
    assert!(fit_mle(&recs(&[(500.0, true), (500.0, true), (500.0, true)])).is_none());
    let steep = recs(&[(1000.0, true), (1001.0, true)]);
    assert!(has(&findings(&steep, Method::Mle), "WB004"));
}

#[test]
fn wb004_does_not_fire_on_tiny() {
    assert!(!has(&findings(&tiny(), Method::Both), "WB004"));
}

// ---- life values ----

#[test]
fn life_values_beta2_eta1000() {
    assert!(close(reliability(500.0, 2.0, 1000.0), 0.778801, 5e-7));
    assert!(close(unreliability(500.0, 2.0, 1000.0), 1.0 - 0.778801, 5e-7));
    assert!(close(b_life(10.0, 2.0, 1000.0), 324.59, 5e-3));
    assert!(close(mean_life(2.0, 1000.0), 886.23, 5e-3));
}

#[test]
fn beta1_mean_is_eta_and_hazard_is_constant() {
    assert!(close(mean_life(1.0, 1234.5), 1234.5, 1e-9));
    for t in [1.0, 10.0, 100.0, 1000.0, 1e5].iter() {
        assert!(close(hazard(*t, 1.0, 500.0), 1.0 / 500.0, 1e-12));
    }
}

// ---- WB010 to WB014 ----

#[test]
fn wb010_small_sample() {
    assert!(has(&findings(&tiny(), Method::Both), "WB010"));
    assert!(!has(&findings(&on_line(2.0, 1000.0), Method::Both), "WB010"));
}

#[test]
fn wb011_poor_straight_line() {
    assert!(has(&findings(&load("mixed_mode.csv"), Method::Both), "WB011"));
    assert!(!has(&findings(&on_line(2.0, 1000.0), Method::Both), "WB011"));
}

#[test]
fn wb012_beta_difference() {
    let f = findings(&tiny(), Method::Both);
    assert!(has(&f, "WB012"));
    let msg = &f.iter().find(|x| x.id == "WB012").expect("WB012").message;
    assert_eq!(msg, "beta from MRR (1.641) and MLE (2.294) differ by more than 20 %");
    assert!(!has(&findings(&tiny(), Method::Mrr), "WB012"));
}

#[test]
fn wb013_heavy_censoring() {
    assert!(has(&findings(&load("bearings.csv"), Method::Both), "WB013"));
    assert!(!has(&findings(&tiny(), Method::Both), "WB013"));
}

#[test]
fn wb014_beta_class() {
    let msgs = |r: Vec<Record>| -> Vec<String> {
        findings(&r, Method::Mrr)
            .into_iter()
            .filter(|f| f.id == "WB014")
            .map(|f| f.message)
            .collect()
    };
    let early = msgs(on_line(0.6, 1000.0));
    assert_eq!(early.len(), 1);
    assert!(early[0].contains("early life"));
    assert!(msgs(on_line(1.0, 1000.0))[0].contains("near-random"));
    assert!(msgs(on_line(5.0, 1000.0))[0].contains("wear-out"));
    assert!(msgs(on_line(2.0, 1000.0)).is_empty());
    let fan = findings(&load("fan_field.csv"), Method::Both);
    let wb014: Vec<&Finding> = fan.iter().filter(|f| f.id == "WB014").collect();
    assert_eq!(wb014.len(), 2);
    assert!(wb014.iter().all(|f| f.message.contains("early life")));
}

#[test]
fn samples_match_the_original_table() {
    // (file, mrr beta, mrr eta, mle beta, mle eta, finding IDs) from the original README.
    let table: Vec<(&str, f64, f64, f64, f64, &str)> = vec![
        ("exact.csv", 2.000, 1000.000, 2.311, 988.151, ""),
        ("tiny.csv", 1.641, 351.363, 2.294, 339.429, "WB010 WB012"),
        ("bearings.csv", 2.585, 4838.896, 2.771, 4810.851, "WB013"),
        ("fan_field.csv", 0.733, 22302.517, 0.776, 22296.283, "WB014 WB014"),
        ("mixed_mode.csv", 0.369, 1976.592, 0.397, 2132.388, "WB011 WB014 WB014"),
    ];
    for (name, mb, me, lb, le, want) in table.iter() {
        let (fits, f) = analyze(&load(name), Method::Both, Axis::X);
        let m = fits.mrr.expect("mrr");
        let l = fits.mle.expect("mle");
        let r3 = |v: f64| (v * 1000.0).round() / 1000.0;
        assert_eq!(r3(m.beta), *mb, "{} mrr beta", name);
        assert_eq!(r3(m.eta), *me, "{} mrr eta", name);
        assert_eq!(r3(l.beta), *lb, "{} mle beta", name);
        assert_eq!(r3(l.eta), *le, "{} mle eta", name);
        let got: Vec<String> = ids(&f);
        let want: Vec<String> = want.split_whitespace().map(|s| s.to_string()).collect();
        assert_eq!(got, want, "{} findings", name);
    }
}

// ---- number formats ----

#[test]
fn python_repr_of_floats() {
    assert_eq!(py_repr(1000.0), "1000.0");
    assert_eq!(py_repr(0.8), "0.8");
    assert_eq!(py_repr(1.04523e-05), "1.04523e-05");
    assert_eq!(py_repr(0.000131652), "0.000131652");
    assert_eq!(py_repr(-85.678), "-85.678");
    assert_eq!(py_repr(1e16), "1e+16");
    assert_eq!(py_repr(123456789012345.0), "123456789012345.0");
}

#[test]
fn g_labels_and_four_places() {
    assert_eq!(g_label(2000.0), "2000");
    assert_eq!(g_label(2.5), "2.5");
    assert_eq!(g_label(1e-5), "1e-05");
    assert_eq!(g_label(1e6), "1e+06");
    assert_eq!(g_label(100000.0), "100000");
    assert_eq!(sig4(4838.896), "4839");
    assert_eq!(sig4(22302.517), "22300");
    assert_eq!(sig4(0.000131652), "0.0001317");
    assert_eq!(sig4(633.0), "633.0");
    assert_eq!(sig4(0.0), "0");
    assert_eq!(round6(2.5854512), 2.58545);
}

#[test]
fn json_writer_sorts_keys_and_escapes() {
    let mut m = std::collections::BTreeMap::new();
    m.insert("b".to_string(), Json::Arr(vec![]));
    m.insert("a".to_string(), Json::Str("x\"\u{e9}".to_string()));
    m.insert("c".to_string(), Json::Obj(std::collections::BTreeMap::new()));
    m.insert("d".to_string(), Json::Null);
    let text = to_json(&Json::Obj(m));
    assert_eq!(text, "{\n  \"a\": \"x\\\"\\u00e9\",\n  \"b\": [],\n  \"c\": {},\n  \"d\": null\n}");
}
