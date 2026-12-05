//! Input, option, and demo tests: each case gives the documented exit code
//! (0 = fit done, 2 = input error or no fit possible, 2 = usage error).

use weibull_kit::cli::run;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn path(rel: &str) -> String {
    format!("{}/{}", env!("CARGO_MANIFEST_DIR"), rel)
}

#[test]
fn missing_file_gives_exit_2() {
    let out = run(&args(&["fit", &path("golden/inputs/does_not_exist.csv")]));
    assert_eq!(out.code, 2);
    assert!(out.stdout.contains("WB001 error: cannot read file: No such file or directory"));
}

#[test]
fn empty_file_gives_exit_2() {
    let out = run(&args(&["fit", &path("golden/inputs/empty.csv")]));
    assert_eq!(out.code, 2);
    assert_eq!(out.stdout, "findings:\nWB001 error: file is empty\n");
}

#[test]
fn bad_value_gives_exit_2() {
    let out = run(&args(&["fit", &path("samples/bad.csv"), "--format", "json"]));
    assert_eq!(out.code, 2);
    assert!(out.stdout.contains("\"WB002\""));
    assert!(out.stdout.contains("status 'X' is not F or S"));
    assert!(out.stdout.contains("\"data\": null"));
}

#[test]
fn wrong_option_gives_exit_2() {
    for bad in [
        vec!["fit", "x.csv", "--nope", "1"],
        vec!["fit", "x.csv", "--method", "best"],
        vec!["fit", "x.csv", "--at", "abc"],
        vec!["fit", "x.csv", "--at"],
        vec!["fit"],
        vec!["fit", "a.csv", "b.csv"],
        vec!["calc", "--eta", "1000"],
        vec!["calc", "--beta", "2", "--eta", "1000", "--format", "xml"],
        vec!["nothing"],
        vec![],
    ]
    .iter()
    {
        let out = run(&args(bad));
        assert_eq!(out.code, 2, "args {:?}", bad);
        assert!(out.stderr.contains("error:"), "args {:?}", bad);
        assert!(out.stdout.is_empty(), "args {:?}", bad);
    }
}

#[test]
fn svg_and_plot_are_not_ported() {
    let out = run(&args(&["fit", &path("samples/tiny.csv"), "--svg", "out.svg"]));
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("not part of the Rust port"));
    let out = run(&args(&["plot", &path("samples/tiny.csv"), "--out", "out.svg"]));
    assert_eq!(out.code, 2);
}

#[test]
fn calc_rejects_zero_beta_with_wb002() {
    let out = run(&args(&["calc", "--beta", "0", "--eta", "1000"]));
    assert_eq!(out.code, 2);
    assert_eq!(out.stderr, "WB002 error: beta and eta must be > 0\n");
}

#[test]
fn calc_text_values() {
    let out = run(&args(&["calc", "--beta", "2", "--eta=1000", "--at", "500"]));
    assert_eq!(out.code, 0);
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert!(lines.contains(&"R(500 h) 0.7788"));
    assert!(lines.contains(&"B10 324.6 h"));
    assert!(lines.contains(&"mean life (MTTF) 886.2 h"));
}

#[test]
fn fit_text_form_and_wb004_mle_only() {
    let out = run(&args(&["fit", &path("samples/tiny.csv"), "--method", "mrr", "--at", "1000"]));
    assert_eq!(out.code, 0);
    let lines: Vec<&str> = out.stdout.lines().collect();
    for want in [
        "method: mrr (rank regression on X)",
        "beta 1.641",
        "eta 351.4 h",
        "r^2 0.9898",
        "mean life (MTTF) 314.3 h",
        "B10 89.16 h",
        "R(1000 h) 0.0038",
        "data: n=5, failures=5, suspensions=0",
    ]
    .iter()
    {
        assert!(lines.contains(want), "missing line {}", want);
    }
    let steep = path("golden/inputs/steep.csv");
    let out = run(&args(&["fit", &steep, "--method", "mle"]));
    assert_eq!(out.code, 2);
    assert!(out.stdout.contains("WB004"));
    let out = run(&args(&["fit", &steep]));
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains("WB004"));
}

#[test]
fn demo_exits_0_with_summary() {
    let out = run(&args(&["demo"]));
    assert_eq!(out.code, 0);
    assert!(out.stdout.starts_with("method: mrr (rank regression on X)\nbeta 2.585\n"));
    assert!(out.stdout.contains("WB013 info: heavy right censoring (11 of 20 units suspended"));
    assert!(out.stdout.ends_with("data: n=20, failures=9, suspensions=11\n"));
}

#[test]
fn help_exits_0() {
    let out = run(&args(&["--help"]));
    assert_eq!(out.code, 0);
    assert!(out.stdout.starts_with("usage: weibull"));
}
