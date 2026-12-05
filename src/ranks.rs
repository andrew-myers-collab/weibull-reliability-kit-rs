//! Johnson adjusted ranks and Bernard median ranks.

use crate::data::Record;

/// Return (time, adjusted rank) for each failure. The records must be sorted.
/// Suspensions change only the positions; they get no rank.
pub fn adjusted_ranks(records: &[Record]) -> Vec<(f64, f64)> {
    let n = records.len();
    let mut j = 0.0_f64;
    let mut out = Vec::new();
    for (idx, rec) in records.iter().enumerate() {
        if rec.failed {
            let reverse = n - idx; // n - i + 1 with a 1-based i
            j += ((n + 1) as f64 - j) / ((1 + reverse) as f64);
            out.push((rec.time, j));
        }
    }
    out
}

/// Bernard approximation of the median rank.
pub fn bernard(j: f64, n: usize) -> f64 {
    (j - 0.3) / (n as f64 + 0.4)
}

/// Return (time, F) for each failure.
pub fn median_ranks(records: &[Record]) -> Vec<(f64, f64)> {
    let n = records.len();
    adjusted_ranks(records)
        .into_iter()
        .map(|(t, j)| (t, bernard(j, n)))
        .collect()
}
