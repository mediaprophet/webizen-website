// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust / WASM "Every mark is a beginning" Creation Loader controller.
//!
//! Animates the Synth-exported SVG wordmark, historical human-creativity marks,
//! constellation ring, and progress thread defined in `/world/loader-art.q42.yaml`
//! and `/world/loader.css` without external JavaScript files. In EWM streaming
//! mode, holds the curtain smoothly until the 600 m catchment + `intenteco`
//! bushland species finish their initial upload so legacy placeholder trees
//! never flash and vanish.

mod lifecycle;
mod state;
mod svg;

pub use lifecycle::{finish, install, on_failed, on_status_update, set_ewm_mode};
