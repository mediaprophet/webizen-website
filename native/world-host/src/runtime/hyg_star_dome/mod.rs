//! 3D HYG v4.2 Navigational Star Dome & Southern Cross / Pointers Overlay.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Projects HYG v4.2 stars admitted from `/data/ewm/space-camp/hyg-bright-stars.q42`
//! (with an immediate 17-star navigational seed while `.q42` streams in) using the
//! exact shared sky basis in `ocs_frames::camera_icrf_unit_vec`.

#![allow(dead_code)]

mod catalog;
mod projection;

#[cfg(test)]
mod tests;

pub use catalog::{
    HygStarDome, HYG_VOLUME_URL,
};
