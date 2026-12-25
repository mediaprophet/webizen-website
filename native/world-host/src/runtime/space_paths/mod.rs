//! Generic charted-USRI path player for Q42 facts in `space-paths.q42`.
//!
//! Paths are N3 producer RDF sealed to Q42. Changing the N3 and resealing the
//! volume changes waypoints without a host rebuild of the sequence facts.
//! No per-path host branch and no extra scene module. Free-fly WASD stays available.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

mod player;
mod q42_loader;

#[cfg(test)]
mod tests;

pub use player::{
    resolve_node, PathPlayer, VOLUME_URL,
};
