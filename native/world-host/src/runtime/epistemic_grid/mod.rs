//! OCS Epistemic 10D Grid, Parent Socket Mount & Ecological Proximity Placement Engine.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Architectural invariant:
//! - Reality (surveyed terrain, LiDAR/DEM, empirical camp/infrastructure) forms the immutable
//!   `Empirical` base-coat anchored to real WGS84 coordinates (`OcsGridAnchor`).
//! - Bitemporal ecological estimates (`ModelEstimate`), community proposals (`Hypothesis`),
//!   structured civics.au branches (`Counterfactual`), and creative realms (`Fictional`)
//!   layer non-destructively over the exact same OCS coordinates.
//! - Zero external JS dependencies: compiles cleanly on both `wasm32-unknown-unknown` and
//!   native `cargo test --lib`.

#![allow(dead_code)]

mod classification;
mod proximity;
mod spatial;

#[cfg(test)]
mod tests;

pub use classification::{
    evaluate_cell_epistemic_confidence, EpistemicConfidence,
};
