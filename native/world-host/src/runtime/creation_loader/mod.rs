//! Pure-Rust / WASM "Every mark is a beginning" Creation Loader controller.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Animates the Synth-exported SVG wordmark, historical human-creativity marks,
//! constellation ring, and progress thread defined in `/world/loader-art.q42.yaml`
//! and `/world/loader.css` without external JavaScript files. In EWM streaming
//! mode, holds the curtain smoothly until the 600 m catchment + `intenteco`
//! bushland species finish their initial upload so legacy placeholder trees
//! never flash and vanish.

#![allow(dead_code)]

mod lifecycle;
mod state;
mod svg;

pub use lifecycle::{finish, install, on_failed, on_status_update, set_ewm_mode};
