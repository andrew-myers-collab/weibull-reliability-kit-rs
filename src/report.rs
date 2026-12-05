//! Run the fits, collect the findings, and write the text or JSON report.

use std::collections::BTreeMap;

use crate::data::{check_fit_possible, failure_count, Finding, Record};
use crate::fmt::{g_label, round6, sig4, to_json, Json};
use crate::life::life_values;
use crate::mle::{fit_mle, MleFit};
use crate::mrr::{fit_mrr, Axis, MrrFit};

/// Which fits to run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Method {
    Mrr,
    Mle,
    Both,
}

/// The fits that ran. The report always lists MRR before MLE.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fits {
    pub mrr: Option<MrrFit>,
    pub mle: Option<MleFit>,
}

impl Fits {
    pub fn is_empty(&self) -> bool {
        self.mrr.is_none() && self.mle.is_none()
    }

    /// (name, beta) for each fit in report order.
    pub fn betas(&self) -> Vec<(&'static str, f64)> {
        let mut out = Vec::new();
        if let Some(f) = &self.mrr {
            out.push(("mrr", f.beta));
        }
        if let Some(f) = &self.mle {
            out.push(("mle", f.beta));
        }
        out
    }
}

/// Run the fits and return them with the findings (WB003, WB004, WB010 to WB014).
pub fn analyze(records: &[Record], method: Method, regress: Axis) -> (Fits, Vec<Finding>) {
    let mut fits = Fits::default();
    let mut findings: Vec<Finding> = Vec::new();
    if let Some(stop) = check_fit_possible(records) {
        return (fits, vec![stop]);
    }
    if method != Method::Mle {
        // check_fit_possible makes sure that MRR has 2 failures at 2 times.
        fits.mrr = fit_mrr(records, regress).ok();
    }
    if method != Method::Mrr {
        fits.mle = fit_mle(records);
        if fits.mle.is_none() {
            findings.push(Finding::new(
                "WB004",
                "warning",
                "MLE has no root in beta [0.01, 100]; MLE skipped".to_string(),
            ));
        }
    }
    let failures = failure_count(records);
    if failures < 6 {
        let msg = format!("small sample; estimates are uncertain ({} failures)", failures);
        findings.push(Finding::new("WB010", "warning", msg));
    }
    if let Some(m) = &fits.mrr {
        if m.r2 < 0.90 {
            let msg = format!(
                "poor straight-line fit (r^2 {:.4}); check for mixed modes or a location parameter",
                m.r2
            );
            findings.push(Finding::new("WB011", "warning", msg));
        }
    }
    if let (Some(m), Some(l)) = (&fits.mrr, &fits.mle) {
        if (m.beta - l.beta).abs() > 0.2 * l.beta {
            let msg = format!(
                "beta from MRR ({:.3}) and MLE ({:.3}) differ by more than 20 %",
                m.beta, l.beta
            );
            findings.push(Finding::new("WB012", "info", msg));
        }
    }
    let last_fail = records
        .iter()
        .filter(|r| r.failed)
        .map(|r| r.time)
        .fold(f64::MIN, f64::max);
    let late = records.iter().filter(|r| !r.failed && r.time > last_fail).count();
    if late as f64 > records.len() as f64 / 2.0 {
        let msg = format!(
            "heavy right censoring ({} of {} units suspended after the last failure); MLE is usually preferred",
            late,
            records.len()
        );
        findings.push(Finding::new("WB013", "info", msg));
    }
    for (name, b) in fits.betas() {
        let text = if (0.9..=1.1).contains(&b) {
            "near-random failures"
        } else if b < 1.0 {
            "early life failures"
        } else if b > 4.0 {
            "rapid wear-out"
        } else {
            continue;
        };
        findings.push(Finding::new("WB014", "info", format!("{} beta {:.3}: {}", name, b, text)));
    }
    (fits, findings)
}

/// Data summary: (n, failures, suspensions).
pub fn summary(records: &[Record]) -> (usize, usize, usize) {
    let failures = failure_count(records);
    (records.len(), failures, records.len() - failures)
}

/// The extra line of a fit: r^2 for MRR, log-likelihood for MLE.
pub enum Extra {
    None,
    R2(f64),
    LogLik(f64),
}

/// Parameter and life-value lines (shared by fit and calc).
pub fn param_lines(beta: f64, eta: f64, extra: Extra, at: &[f64], bs: &[f64], unit: &str) -> Vec<String> {
    let v = life_values(beta, eta, at, bs);
    let mut lines = vec![format!("beta {:.3}", beta), format!("eta {} {}", sig4(eta), unit)];
    match extra {
        Extra::R2(r2) => lines.push(format!("r^2 {:.4}", r2)),
        Extra::LogLik(ll) => lines.push(format!("log-likelihood {:.2}", ll)),
        Extra::None => {}
    }
    lines.push(format!("mean life (MTTF) {} {}", sig4(v.mean_life), unit));
    for (p, x) in &v.b_life {
        lines.push(format!("B{} {} {}", g_label(*p), sig4(*x), unit));
    }
    for (t, r, h) in &v.points {
        let label = g_label(*t);
        lines.push(format!("R({} {}) {:.4}", label, unit, r));
        lines.push(format!("h({} {}) {} per {}", label, unit, sig4(*h), unit));
    }
    lines
}

/// Finding lines of the text report.
pub fn finding_lines(findings: &[Finding]) -> Vec<String> {
    if findings.is_empty() {
        return vec!["findings: none".to_string()];
    }
    let mut lines = vec!["findings:".to_string()];
    for f in findings {
        lines.push(format!("{} {}: {}", f.id, f.level, f.message));
    }
    lines
}

/// The text report. `records` is None when the file could not be read.
pub fn text_report(records: Option<&[Record]>, fits: &Fits, findings: &[Finding], at: &[f64], bs: &[f64], unit: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    if let Some(m) = &fits.mrr {
        let axis = if m.regress == Axis::X { "X" } else { "Y" };
        out.push(format!("method: mrr (rank regression on {})", axis));
        out.extend(param_lines(m.beta, m.eta, Extra::R2(m.r2), at, bs, unit));
        out.push(String::new());
    }
    if let Some(l) = &fits.mle {
        out.push("method: mle (maximum likelihood)".to_string());
        out.extend(param_lines(l.beta, l.eta, Extra::LogLik(l.log_likelihood), at, bs, unit));
        out.push(String::new());
    }
    out.extend(finding_lines(findings));
    if let Some(recs) = records {
        let (n, failures, suspensions) = summary(recs);
        out.push(format!("data: n={}, failures={}, suspensions={}", n, failures, suspensions));
    }
    out.join("\n")
}

/// Life values as JSON members: mean_life, b_life, reliability, hazard (6 significant places).
/// Keys are the `%g` labels; a later equal label replaces an earlier one.
pub fn life_json(beta: f64, eta: f64, at: &[f64], bs: &[f64], obj: &mut BTreeMap<String, Json>) {
    let v = life_values(beta, eta, at, bs);
    let mut b_life = BTreeMap::new();
    for (p, x) in &v.b_life {
        b_life.insert(g_label(*p), Json::Num(round6(*x)));
    }
    let mut rel = BTreeMap::new();
    let mut haz = BTreeMap::new();
    for (t, r, h) in &v.points {
        rel.insert(g_label(*t), Json::Num(round6(*r)));
        haz.insert(g_label(*t), Json::Num(round6(*h)));
    }
    obj.insert("mean_life".to_string(), Json::Num(round6(v.mean_life)));
    obj.insert("b_life".to_string(), Json::Obj(b_life));
    obj.insert("reliability".to_string(), Json::Obj(rel));
    obj.insert("hazard".to_string(), Json::Obj(haz));
}

fn finding_json(f: &Finding) -> Json {
    let mut m = BTreeMap::new();
    m.insert("id".to_string(), Json::Str(f.id.clone()));
    m.insert("level".to_string(), Json::Str(f.level.clone()));
    m.insert("message".to_string(), Json::Str(f.message.clone()));
    Json::Obj(m)
}

/// The JSON report: data, fits, findings (keys sorted, 6 significant places).
pub fn json_report(records: Option<&[Record]>, fits: &Fits, findings: &[Finding], at: &[f64], bs: &[f64], unit: &str) -> String {
    let data = match records {
        None => Json::Null,
        Some(recs) => {
            let (n, failures, suspensions) = summary(recs);
            let mut m = BTreeMap::new();
            m.insert("n".to_string(), Json::Int(n as i64));
            m.insert("failures".to_string(), Json::Int(failures as i64));
            m.insert("suspensions".to_string(), Json::Int(suspensions as i64));
            m.insert("unit".to_string(), Json::Str(unit.to_string()));
            Json::Obj(m)
        }
    };
    let mut fit_map = BTreeMap::new();
    if let Some(m) = &fits.mrr {
        let mut obj = BTreeMap::new();
        obj.insert("beta".to_string(), Json::Num(round6(m.beta)));
        obj.insert("eta".to_string(), Json::Num(round6(m.eta)));
        obj.insert("r2".to_string(), Json::Num(round6(m.r2)));
        obj.insert("regress".to_string(), Json::Str(m.regress.code().to_string()));
        life_json(m.beta, m.eta, at, bs, &mut obj);
        fit_map.insert("mrr".to_string(), Json::Obj(obj));
    }
    if let Some(l) = &fits.mle {
        let mut obj = BTreeMap::new();
        obj.insert("beta".to_string(), Json::Num(round6(l.beta)));
        obj.insert("eta".to_string(), Json::Num(round6(l.eta)));
        obj.insert("log_likelihood".to_string(), Json::Num(round6(l.log_likelihood)));
        life_json(l.beta, l.eta, at, bs, &mut obj);
        fit_map.insert("mle".to_string(), Json::Obj(obj));
    }
    let mut doc = BTreeMap::new();
    doc.insert("data".to_string(), data);
    doc.insert("fits".to_string(), Json::Obj(fit_map));
    doc.insert("findings".to_string(), Json::Arr(findings.iter().map(finding_json).collect()));
    to_json(&Json::Obj(doc))
}

/// The JSON document of the calc command. Beta and eta are not rounded.
pub fn calc_json(beta: f64, eta: f64, at: &[f64], bs: &[f64], unit: &str) -> String {
    let mut obj = BTreeMap::new();
    obj.insert("beta".to_string(), Json::Num(beta));
    obj.insert("eta".to_string(), Json::Num(eta));
    obj.insert("unit".to_string(), Json::Str(unit.to_string()));
    life_json(beta, eta, at, bs, &mut obj);
    to_json(&Json::Obj(obj))
}
