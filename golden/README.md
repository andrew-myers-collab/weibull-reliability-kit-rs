# Golden cases

Each case was made by running the original Python tool `weibull-reliability-kit` (Python 3.14, Windows)
on the inputs in `inputs/`. The inputs are the synthetic sample files of the original plus small
synthetic edge-case files. No expected value was written by hand.

Files per case:

- `<case>.args`: the command line, one argument per line. An argument that starts with `inputs/` is a file in this folder.
- `<case>.out`: the standard output of the original.
- `<case>.err`: the standard error of the original (empty for most cases).
- `<case>.code`: the exit code of the original.

`tests/golden.rs` runs each case through the port and compares the result with these files. The text
must be equal. If the text is not equal, each number must be within one unit of the last printed place
of the golden number (for example 2.58545 against 2.58546). This allows for last-bit differences
between the C math libraries of Python and Rust on different runners. All other text must be equal.

| Case | Kind | Exit |
|------|------|------|
| bearings_text, bearings_json | clean fit with heavy censoring (WB013); the demo | 0 |
| exact_text, exact_json | clean case, no findings | 0 |
| tiny_json, tiny_mrr_y_text | small sample (WB010, WB012); regression on Y, repeated --at and --b, --unit | 0 |
| fan_field_json | early-life failures (WB014 x2) | 0 |
| mixed_mode_text, mixed_mode_json | planted defect: two failure modes (WB011, WB014 x2) | 0 |
| bad_text, bad_json, bad_values_json | planted defects: WB001 and WB002 input errors | 2 |
| steep_mle_json, steep_both_text | edge case: MLE has no root (WB004) | 2 / 0 |
| one_failure_json | edge case: one failure (WB003) | 2 |
| empty_text, missing_col_json, missing_file_text | edge cases: empty file, missing column, missing file (WB001) | 2 |
| quoted_crlf_text | edge case: byte-order mark, CRLF, quoted cells, digit separator, blank rows | 0 |
| calc_text, calc_json, calc_bad | the calc command; beta 0 gives WB002 | 0 / 0 / 2 |

All data is synthetic.
