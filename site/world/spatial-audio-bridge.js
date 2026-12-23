// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Retired JavaScript audio shim (AUD-01): all spatial HRTF WebAudio synthesis,
// .qac cue decoding, AcousticSPLCap <= -6.0 dBFS limiting, and -12 dB narrator
// ducking now execute inside the unified Rust/WASM world-host audio engine.
// Kept side-effect-free (zero fetch, zero AudioContext, zero global listeners).

export async function unlock() { return false; }
export function setNarratorDuck(_active) {}
export function setMasterVolume(_level) {}
export async function playCue(_detail = {}) { return false; }
export async function setEnabled(_on, _opts = {}) { return false; }
