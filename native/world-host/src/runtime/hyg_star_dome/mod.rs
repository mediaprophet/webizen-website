// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! HYG v4.2 navigational star catalog loader (`hyg-bright-stars.q42`) feeding the primary
//! GPU-instanced 3D HEALPix Stellar Octree (`runtime::stellar_octree`).
//!
//! `<svg id="hyg-star-dome-svg">` is retired as the primary star renderer and remains only
//! as an optional accessibility (`role="img"` / `aria-label`) fallback when GPU rendering
//! is unavailable.

mod catalog;
mod projection;

#[cfg(test)]
mod tests;

pub use catalog::{
    HygStar, HygStarDome, HYG_DEFAULT_FOV_Y_RAD, HYG_STAR_DOME_SVG_ID, HYG_VOLUME_URL,
};
