//! Median rank regression (rank regression on X or on Y).

use crate::data::Record;
use crate::numeric::compensated_sum;
use crate::ranks::median_ranks;

/// The regression axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Axis {
    X,
    Y,
}

impl Axis {
    /// The option value ("x" or "y").
    pub fn code(self) -> &'static str {
        match self {
            Axis::X => "x",
            Axis::Y => "y",
        }
    }
}

/// Result of a rank regression.
#[derive(Debug, Clone, PartialEq)]
pub struct MrrFit {
    pub beta: f64,
    pub eta: f64,
    pub r2: f64,
    pub regress: Axis,
}

/// Fit beta and eta from the failure points.
pub fn fit_mrr(records: &[Record], regress: Axis) -> Result<MrrFit, String> {
    let pts = median_ranks(records);
    let mut times: Vec<f64> = pts.iter().map(|p| p.0).collect();
    times.sort_by(|a, b| a.total_cmp(b));
    times.dedup();
    if pts.len() < 2 || times.len() < 2 {
        return Err("need at least 2 failures at 2 different times".to_string());
    }
    let xs: Vec<f64> = pts.iter().map(|p| p.0.ln()).collect();
    let ys: Vec<f64> = pts.iter().map(|p| (-(1.0 - p.1).ln()).ln()).collect();
    let n = xs.len() as f64;
    let xm = compensated_sum(&xs) / n;
    let ym = compensated_sum(&ys) / n;
    let dx: Vec<f64> = xs.iter().map(|x| x - xm).collect();
    let dy: Vec<f64> = ys.iter().map(|y| y - ym).collect();
    let sxx = compensated_sum(&dx.iter().map(|d| d * d).collect::<Vec<f64>>());
    let syy = compensated_sum(&dy.iter().map(|d| d * d).collect::<Vec<f64>>());
    let sxy = compensated_sum(&dx.iter().zip(dy.iter()).map(|(a, b)| a * b).collect::<Vec<f64>>());
    let (beta, eta) = match regress {
        Axis::X => {
            let b = sxy / syy;
            let a = xm - b * ym;
            (1.0 / b, a.exp())
        }
        Axis::Y => {
            let d = sxy / sxx;
            let c = ym - d * xm;
            (d, (-c / d).exp())
        }
    };
    Ok(MrrFit {
        beta,
        eta,
        r2: sxy * sxy / (sxx * syy),
        regress,
    })
}
