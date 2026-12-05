//! Two-parameter Weibull analysis for failure and suspension data.
//! Rust port of the Python tool `weibull-reliability-kit`. No external crates.

pub mod cli;
pub mod data;
pub mod fmt;
pub mod life;
pub mod mle;
pub mod mrr;
pub mod numeric;
pub mod ranks;
pub mod report;
