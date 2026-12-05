# weibull-reliability-kit-rs

[![ci](https://github.com/andrew-myers-collab/weibull-reliability-kit-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/andrew-myers-collab/weibull-reliability-kit-rs/actions/workflows/ci.yml)

Rust port of the Python tool `weibull-reliability-kit`: a two-parameter Weibull fit for failure and suspension data, with the same rules, rounding, and exit codes.

## Problem

Life data from tests or from the field mixes failed units with units that are still running (suspensions). A fit that ignores the suspensions, or uses the wrong ranks, gives a life estimate that is too low. This tool fits a two-parameter Weibull distribution to failure and suspension data with median rank regression (MRR) and with maximum likelihood (MLE). It prints the shape and scale, mean life, B-life, reliability and hazard at given times, and data warnings. It uses the Rust standard library only (no crates).

## Quick start

Rust stable (edition 2021). No other install step.

```
cargo run --quiet -- demo
cargo run --quiet -- fit samples/bearings.csv --at 2000 --b 10
cargo run --quiet -- fit samples/tiny.csv --format json
cargo run --quiet -- calc --beta 2 --eta 1000 --at 500 --b 10
cargo test
```

Commands (the same names, options, and defaults as the original):

- `fit FILE.csv [--method mrr|mle|both] [--regress x|y] [--at T ...] [--b P ...] [--unit TEXT] [--format text|json]`. Defaults: `both`, `x`, `--b 10`, `--unit h`. `--at` and `--b` repeat.
- `calc --beta B --eta E [--at T ...] [--b P ...] [--unit TEXT] [--format text|json]` prints the life values for given parameters.
- `demo` runs `fit samples/bearings.csv --at 2000 --b 10` (the demo of the original) and prints the text report. The sample is built into the binary.

Exit codes: 0 = fit done (warnings allowed); 2 = input error, no fit possible, or usage error.

## Input format

CSV with a header row. Columns: `unit_id` (text), `time` (number > 0, any unit), `status` (`F` = failure, `S` = suspension, any case), optional `count` (integer >= 1, default 1). A row with count k stands for k units with the same time and status. Header names are trimmed and not case-sensitive. A byte-order mark, CRLF line ends, quoted cells, and blank rows are accepted.

```
unit_id,time,status,count
DEMO-U01,100,F,
DEMO-U02,150,S,
DEMO-U03,200,F,2
```

The tool sorts the units by time. At equal time, failures come before suspensions.

## Sample output

Real output of `cargo run --quiet -- demo` (the same text as the golden file `golden/bearings_text.out`, which the original wrote):

```
method: mrr (rank regression on X)
beta 2.585
eta 4839 h
r^2 0.9760
mean life (MTTF) 4297 h
B10 2026 h
R(2000 h) 0.9032
h(2000 h) 0.0001317 per h

method: mle (maximum likelihood)
beta 2.771
eta 4811 h
log-likelihood -85.68
mean life (MTTF) 4282 h
B10 2136 h
R(2000 h) 0.9159
h(2000 h) 0.0001217 per h

findings:
WB013 info: heavy right censoring (11 of 20 units suspended after the last failure); MLE is usually preferred
data: n=20, failures=9, suspensions=11
```

`--format json` gives the same values with sorted keys and 6 significant places:
`{"data": {...}, "fits": {"mrr": {"beta", "eta", "r2", "regress", "mean_life", "b_life", "reliability", "hazard"}, "mle": {... "log_likelihood" ...}}, "findings": [...]}`. See `golden/bearings_json.out`.

## Methods

- **Johnson adjusted ranks.** N is the number of all units. For the unit at sorted position i (1-based), the reverse rank is N - i + 1. For each failure, j = j_prev + (N + 1 - j_prev) / (1 + reverse rank), with j_prev = 0 at the start. Suspensions change only the positions.
- **Bernard median rank.** F = (j - 0.3) / (N + 0.4).
- **Rank regression.** Each failure gives x = ln(t), y = ln(-ln(1 - F)). On X (default): x = a + b y, beta = 1/b, eta = exp(a). On Y: y = c + d x, beta = d, eta = exp(-c/d). r^2 = Sxy^2 / (Sxx Syy).
- **Maximum likelihood (right-censored).** Beta is the root of g(beta) = sum_all(t^beta ln t) / sum_all(t^beta) - 1/beta - (1/r) sum_fail(ln t). g increases with beta; the tool solves g = 0 by bisection on [0.01, 100] until the interval is less than 1e-12 relative. Then eta = (sum_all(t^beta) / r)^(1/beta).
- **Life values.** R(t) = exp(-(t/eta)^beta); h(t) = (beta/eta)(t/eta)^(beta - 1); B_p = eta (-ln(1 - p/100))^(1/beta); mean life (MTTF) = eta Gamma(1 + 1/beta).

The mean life is the mean time to failure. It equals MTBF only for a non-repairable item, or when each failure is followed by a renewal (as-good-as-new repair).

## Findings

| ID | Level | Condition |
|----|-------|-----------|
| WB001 | error | File or column missing, bad number, status not F or S |
| WB002 | error | Time <= 0 or count < 1 (calc: beta or eta <= 0) |
| WB003 | error | Fewer than 2 failures, or all failures at one time (no fit) |
| WB004 | warning | MLE has no root in [0.01, 100]; MLE skipped, MRR may still run |
| WB010 | warning | Fewer than 6 failures: small sample; estimates are uncertain |
| WB011 | warning | MRR r^2 < 0.90: poor straight-line fit; check for mixed modes or a location parameter |
| WB012 | info | MRR beta and MLE beta differ by more than 20 % of the MLE value |
| WB013 | info | More than half of the units are suspensions above the last failure time (heavy right censoring; MLE is usually preferred) |
| WB014 | info | Per fit: beta between 0.9 and 1.1 (near-random), else beta < 1 (early life failures), or beta > 4 (rapid wear-out) |

## Design notes

- One small library (`src/`) and a thin binary. `cli::run` returns the exit code and the output text, so the tests call it in the same process.
- Modules follow the steps of the method: `data` (CSV, WB001 to WB003), `ranks`, `mrr`, `mle`, `life`, `report` (WB004, WB010 to WB014, text and JSON), `fmt` (number formats).
- Same numbers as the original: Python 3.12 and later add floats in `sum()` with Neumaier compensation, so the port uses the same compensated sum. The bisection uses the same interval, stop rule, and overflow guard (t / t_max inside the powers).
- Rust has no stable gamma function. `numeric::gamma` is a Lanczos approximation (g = 7, 9 terms); its relative error against Python `math.gamma` is below 1e-13 for the arguments the tool uses.
- Number formats are built from Rust's correctly rounded `{:e}` and `{:.N}` formats: Python `repr` for JSON floats, `%g` for time and percent labels, and the 4-significant-place rule of the text report.
- The JSON writer is about 100 lines of standard Rust (sorted keys through `BTreeMap`, 2-space indent, ASCII output). No crates.

## Differences from the original

- **SVG probability plot not ported.** The `plot` command and the `fit --svg` option give a usage error (exit 2). The spec of the port leaves out SVG output.
- **New `demo` command.** It runs the demo command of the original without the plot, so the "plot written" line is not printed.
- **Option parsing is simpler than Python argparse.** Option abbreviations (for example `--meth`) and per-command `-h` are not accepted. Usage error text is shorter; the exit code (2) is the same.
- **Cases where the original stops with a Python traceback.** A file that is not UTF-8 gives WB001 "cannot read file" (exit 2). `--at 0` with beta < 1 gives an infinite hazard (`inf`, JSON `Infinity`), and a negative `--at` gives `NaN`; the original raises an exception for these.
- **Golden comparison tolerance.** Golden tests accept one unit in the last printed place (see `golden/README.md`).

## Limits

- Two-parameter Weibull only. No three-parameter fit (location t0).
- No confidence bounds (Fisher matrix, likelihood ratio, beta-binomial).
- Bernard approximation only; no exact (beta) median ranks.
- Right-censored data only. No interval, left, or grouped-interval censored data.
- No other distributions and no distribution comparison.
- No mixture fits, no Weibayes, no reliability growth, no repairable-system analysis, no warranty data, no test planning.
- The code was written on a computer without a Rust compiler; GitHub Actions compiles and tests it.

## References

- IEC 61649:2008, Weibull analysis, Edition 2.0.
- Abernethy, R. B., The New Weibull Handbook, 5th edition, 2006.
- NIST/SEMATECH e-Handbook of Statistical Methods, sections 8.1.6.2 and 8.4.1.3.

All data is synthetic.

The tool fits the model; an engineer judges if the model fits the physics.

## License

MIT License. See `LICENSE`.
