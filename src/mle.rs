//! Maximum likelihood fit for right-censored data (profile equation in beta).

use crate::data::Record;
use crate::numeric::compensated_sum;

/// Search interval for beta.
pub const BETA_LO: f64 = 0.01;
pub const BETA_HI: f64 = 100.0;

/// Result of a maximum likelihood fit.
#[derive(Debug, Clone, PartialEq)]
pub struct MleFit {
    pub beta: f64,
    pub eta: f64,
    pub log_likelihood: f64,
}

fn max_time(records: &[Record]) -> f64 {
    records.iter().map(|r| r.time).fold(f64::MIN, f64::max)
}

/// Profile equation g(beta); the MLE is its root.
/// The powers use t / t_max, so no term is above 1 and large times do not overflow.
pub fn profile_g(beta: f64, records: &[Record]) -> f64 {
    let tmax = max_time(records);
    let lf: Vec<f64> = records.iter().filter(|r| r.failed).map(|r| r.time.ln()).collect();
    let w: Vec<f64> = records.iter().map(|r| (r.time / tmax).powf(beta)).collect();
    let wl: Vec<f64> = w.iter().zip(records.iter()).map(|(wi, r)| wi * r.time.ln()).collect();
    let sw = compensated_sum(&w);
    let swl = compensated_sum(&wl);
    swl / sw - 1.0 / beta - compensated_sum(&lf) / lf.len() as f64
}

/// Log-likelihood of the right-censored sample.
pub fn log_likelihood(beta: f64, eta: f64, records: &[Record]) -> f64 {
    let mut total = 0.0;
    for r in records {
        let z = (r.time / eta).powf(beta);
        if r.failed {
            total += beta.ln() - beta * eta.ln() + (beta - 1.0) * r.time.ln() - z;
        } else {
            total -= z;
        }
    }
    total
}

/// Return the MLE fit, or None when g has no root in [0.01, 100].
pub fn fit_mle(records: &[Record]) -> Option<MleFit> {
    let r = records.iter().filter(|rec| rec.failed).count();
    if r < 1 {
        return None;
    }
    let mut lo = BETA_LO;
    let mut hi = BETA_HI;
    // NaN fails both tests, so it also means "no root".
    if !(profile_g(lo, records) < 0.0 && 0.0 < profile_g(hi, records)) {
        return None;
    }
    // g increases with beta, so bisection keeps the sign change.
    for _ in 0..500 {
        if hi - lo < 1e-12 * hi {
            break;
        }
        let mid = (lo + hi) / 2.0;
        if profile_g(mid, records) < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let beta = (lo + hi) / 2.0;
    let tmax = max_time(records);
    let w: Vec<f64> = records.iter().map(|rec| (rec.time / tmax).powf(beta)).collect();
    let s = compensated_sum(&w);
    let eta = tmax * (s / r as f64).powf(1.0 / beta);
    Some(MleFit {
        beta,
        eta,
        log_likelihood: log_likelihood(beta, eta, records),
    })
}
