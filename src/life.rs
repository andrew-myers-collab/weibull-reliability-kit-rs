//! Life values of a two-parameter Weibull distribution.

use crate::numeric::gamma;

/// Reliability R(t) = exp(-(t/eta)^beta).
pub fn reliability(t: f64, beta: f64, eta: f64) -> f64 {
    (-(t / eta).powf(beta)).exp()
}

/// Unreliability F(t) = 1 - R(t).
pub fn unreliability(t: f64, beta: f64, eta: f64) -> f64 {
    1.0 - reliability(t, beta, eta)
}

/// Hazard h(t) = (beta/eta) (t/eta)^(beta - 1).
pub fn hazard(t: f64, beta: f64, eta: f64) -> f64 {
    (beta / eta) * (t / eta).powf(beta - 1.0)
}

/// Time by which p percent of units fail.
pub fn b_life(p: f64, beta: f64, eta: f64) -> f64 {
    eta * (-(1.0 - p / 100.0).ln()).powf(1.0 / beta)
}

/// Mean life (MTTF) = eta Gamma(1 + 1/beta).
pub fn mean_life(beta: f64, eta: f64) -> f64 {
    eta * gamma(1.0 + 1.0 / beta)
}

/// Life values for one parameter pair.
/// `b_life` has one entry per distinct percent, in first-seen order.
/// `points` has one entry per requested time, repeats kept: (t, R(t), h(t)).
#[derive(Debug, Clone, PartialEq)]
pub struct LifeValues {
    pub mean_life: f64,
    pub b_life: Vec<(f64, f64)>,
    pub points: Vec<(f64, f64, f64)>,
}

pub fn life_values(beta: f64, eta: f64, at: &[f64], bs: &[f64]) -> LifeValues {
    let mut b: Vec<(f64, f64)> = Vec::new();
    for &p in bs {
        if !b.iter().any(|(q, _)| *q == p) {
            b.push((p, b_life(p, beta, eta)));
        }
    }
    let points = at
        .iter()
        .map(|&t| (t, reliability(t, beta, eta), hazard(t, beta, eta)))
        .collect();
    LifeValues {
        mean_life: mean_life(beta, eta),
        b_life: b,
        points,
    }
}
