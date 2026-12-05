//! Command line: fit, calc, demo.
//!
//! `run` returns the exit code and the output text, so tests can call it
//! without a child process. `main.rs` only prints the result.

use crate::data::{parse_float, parse_records, read_csv, Finding, Record};
use crate::mrr::Axis;
use crate::report::{analyze, calc_json, json_report, param_lines, text_report, Extra, Fits, Method};

/// Result of one command.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Outcome {
    fn ok(code: i32, stdout: String) -> Outcome {
        Outcome {
            code,
            stdout,
            stderr: String::new(),
        }
    }
}

/// Sample data of the demo (built into the binary, so the demo runs from any folder).
const DEMO_CSV: &str = include_str!("../samples/bearings.csv");

const USAGE: &str = "usage: weibull [-h] {fit,calc,demo} ...";

const HELP: &str = "usage: weibull [-h] {fit,calc,demo} ...

Two-parameter Weibull fit for life data.

commands:
  fit FILE.csv [--method mrr|mle|both] [--regress x|y] [--at T ...] [--b P ...]
               [--unit TEXT] [--format text|json]
  calc --beta B --eta E [--at T ...] [--b P ...] [--unit TEXT] [--format text|json]
  demo         fit samples/bearings.csv --at 2000 --b 10

exit codes: 0 = fit done (warnings allowed); 2 = input error or no fit possible
";

fn usage_error(prog: &str, msg: &str) -> Outcome {
    Outcome {
        code: 2,
        stdout: String::new(),
        stderr: format!("{}\n{}: error: {}\n", USAGE, prog, msg),
    }
}

/// Split arguments into positionals and (option, value) pairs.
/// Each option in `known` takes one value: "--name value" or "--name=value".
fn split_args(args: &[String], known: &[&str]) -> Result<(Vec<String>, Vec<(String, String)>), String> {
    let mut positionals = Vec::new();
    let mut options = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let looks_like_option = arg.starts_with('-') && arg.len() > 1 && parse_float(arg).is_none();
        if !looks_like_option {
            positionals.push(arg.clone());
            i += 1;
            continue;
        }
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) => (n.to_string(), Some(v.to_string())),
            None => (arg.clone(), None),
        };
        if !known.iter().any(|k| *k == name) {
            return Err(format!("unrecognized arguments: {}", arg));
        }
        let value = match inline {
            Some(v) => v,
            None => {
                if i + 1 >= args.len() || args[i + 1].starts_with("--") {
                    return Err(format!("argument {}: expected one argument", name));
                }
                i += 1;
                args[i].clone()
            }
        };
        options.push((name, value));
        i += 1;
    }
    Ok((positionals, options))
}

fn float_option(name: &str, value: &str) -> Result<f64, String> {
    parse_float(value).ok_or_else(|| format!("argument {}: invalid float value: '{}'", name, value))
}

fn choice<'a>(name: &str, value: &str, choices: &[&'a str]) -> Result<&'a str, String> {
    for c in choices.iter() {
        if *c == value {
            return Ok(*c);
        }
    }
    let list: Vec<String> = choices.iter().map(|c| format!("'{}'", c)).collect();
    Err(format!(
        "argument {}: invalid choice: '{}' (choose from {})",
        name,
        value,
        list.join(", ")
    ))
}

/// Options of the fit command.
#[derive(Debug, Clone, PartialEq)]
pub struct FitArgs {
    pub file: String,
    pub method: Method,
    pub regress: Axis,
    pub at: Vec<f64>,
    pub bs: Vec<f64>,
    pub unit: String,
    pub json: bool,
}

fn parse_fit(args: &[String]) -> Result<FitArgs, String> {
    let known = ["--method", "--regress", "--at", "--b", "--unit", "--format", "--svg"];
    let (positionals, options) = split_args(args, &known)?;
    let mut a = FitArgs {
        file: String::new(),
        method: Method::Both,
        regress: Axis::X,
        at: Vec::new(),
        bs: Vec::new(),
        unit: "h".to_string(),
        json: false,
    };
    for (name, value) in &options {
        match name.as_str() {
            "--method" => {
                a.method = match choice(name, value, &["mrr", "mle", "both"])? {
                    "mrr" => Method::Mrr,
                    "mle" => Method::Mle,
                    _ => Method::Both,
                }
            }
            "--regress" => {
                a.regress = if choice(name, value, &["x", "y"])? == "x" { Axis::X } else { Axis::Y }
            }
            "--at" => a.at.push(float_option(name, value)?),
            "--b" => a.bs.push(float_option(name, value)?),
            "--unit" => a.unit = value.clone(),
            "--format" => a.json = choice(name, value, &["text", "json"])? == "json",
            _ => return Err("argument --svg: SVG output is not part of the Rust port".to_string()),
        }
    }
    match positionals.len() {
        0 => return Err("the following arguments are required: file".to_string()),
        1 => a.file = positionals[0].clone(),
        _ => return Err(format!("unrecognized arguments: {}", positionals[1..].join(" "))),
    }
    if a.bs.is_empty() {
        a.bs.push(10.0);
    }
    Ok(a)
}

/// Report text and exit code for parsed records (or the read errors).
pub fn fit_outcome(parsed: Result<Vec<Record>, Vec<Finding>>, a: &FitArgs) -> Outcome {
    let (records, fits, findings) = match parsed {
        Ok(recs) => {
            let (fits, findings) = analyze(&recs, a.method, a.regress);
            (Some(recs), fits, findings)
        }
        Err(errors) => (None, Fits::default(), errors),
    };
    let body = if a.json {
        json_report(records.as_deref(), &fits, &findings, &a.at, &a.bs, &a.unit)
    } else {
        text_report(records.as_deref(), &fits, &findings, &a.at, &a.bs, &a.unit)
    };
    let code = if fits.is_empty() { 2 } else { 0 };
    Outcome::ok(code, body + "\n")
}

fn run_fit(args: &[String]) -> Outcome {
    match parse_fit(args) {
        Ok(a) => fit_outcome(read_csv(&a.file), &a),
        Err(msg) => usage_error("weibull fit", &msg),
    }
}

fn run_calc(args: &[String]) -> Outcome {
    let known = ["--beta", "--eta", "--at", "--b", "--unit", "--format"];
    let (positionals, options) = match split_args(args, &known) {
        Ok(parts) => parts,
        Err(msg) => return usage_error("weibull calc", &msg),
    };
    if !positionals.is_empty() {
        return usage_error("weibull calc", &format!("unrecognized arguments: {}", positionals.join(" ")));
    }
    let mut beta: Option<f64> = None;
    let mut eta: Option<f64> = None;
    let mut at: Vec<f64> = Vec::new();
    let mut bs: Vec<f64> = Vec::new();
    let mut unit = "h".to_string();
    let mut json = false;
    for (name, value) in &options {
        let step: Result<(), String> = match name.as_str() {
            "--beta" => float_option(name, value).map(|v| beta = Some(v)),
            "--eta" => float_option(name, value).map(|v| eta = Some(v)),
            "--at" => float_option(name, value).map(|v| at.push(v)),
            "--b" => float_option(name, value).map(|v| bs.push(v)),
            "--unit" => {
                unit = value.clone();
                Ok(())
            }
            _ => choice(name, value, &["text", "json"]).map(|c| json = c == "json"),
        };
        if let Err(msg) = step {
            return usage_error("weibull calc", &msg);
        }
    }
    let (beta, eta) = match (beta, eta) {
        (Some(b), Some(e)) => (b, e),
        (None, Some(_)) => return usage_error("weibull calc", "the following arguments are required: --beta"),
        (Some(_), None) => return usage_error("weibull calc", "the following arguments are required: --eta"),
        (None, None) => {
            return usage_error("weibull calc", "the following arguments are required: --beta, --eta")
        }
    };
    if bs.is_empty() {
        bs.push(10.0);
    }
    if beta <= 0.0 || eta <= 0.0 {
        return Outcome {
            code: 2,
            stdout: String::new(),
            stderr: "WB002 error: beta and eta must be > 0\n".to_string(),
        };
    }
    let body = if json {
        calc_json(beta, eta, &at, &bs, &unit)
    } else {
        param_lines(beta, eta, Extra::None, &at, &bs, &unit).join("\n")
    };
    Outcome::ok(0, body + "\n")
}

/// The demo: fit the bearing sample at 2000 h with B10 and print the text report.
pub fn run_demo() -> Outcome {
    let a = FitArgs {
        file: "samples/bearings.csv".to_string(),
        method: Method::Both,
        regress: Axis::X,
        at: vec![2000.0],
        bs: vec![10.0],
        unit: "h".to_string(),
        json: false,
    };
    fit_outcome(parse_records(DEMO_CSV), &a)
}

/// Run one command line (without the program name).
pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() {
        return usage_error("weibull", "the following arguments are required: cmd");
    }
    let rest = &args[1..];
    match args[0].as_str() {
        "-h" | "--help" => Outcome::ok(0, HELP.to_string()),
        "fit" => run_fit(rest),
        "calc" => run_calc(rest),
        "demo" => {
            if rest.is_empty() {
                run_demo()
            } else {
                usage_error("weibull demo", &format!("unrecognized arguments: {}", rest.join(" ")))
            }
        }
        "plot" => usage_error("weibull", "the plot command (SVG output) is not part of the Rust port"),
        other => usage_error(
            "weibull",
            &format!("argument cmd: invalid choice: '{}' (choose from 'fit', 'calc', 'demo')", other),
        ),
    }
}
