// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Living Biosphere Species Instrument:
//! - Full 11-guild multi-kingdom biosphere model (`guilds.rs`).
//! - Generic, data-driven fauna behavioral state machine (`fauna_fsm.rs`).
//! - Guild-aware flora/fungi/lichen/bryophyte/kelp wind & Euler-Bernoulli cohort kinematics (`flora_kinematics.rs`).
//! - Opt-in spatial `.qac` vocalization trigger with inverse-distance attenuation.
//! - Real Rhizosphere & Mycelium X-Ray Lens controller backed by decoded `.10d`/`.emf`/`.m64` buffers (`rhizosphere_lens.rs`).
//! - Q42 SPARQL Species Inspection Card & Field Guide drawer builders (`card_renderer.rs`).

#[cfg(target_arch = "wasm32")]
mod audio_wasm;
mod card_renderer;
mod entry;
mod fauna_fsm;
#[cfg(target_arch = "wasm32")]
mod field_guide_wasm;
mod flora_kinematics;
mod guilds;
#[cfg(target_arch = "wasm32")]
mod instrument_panel;
#[cfg(target_arch = "wasm32")]
mod q42_index;
#[cfg(target_arch = "wasm32")]
mod qac_wasm;
#[cfg(target_arch = "wasm32")]
mod rhizosphere_cutaway;
mod rhizosphere_lens;
#[cfg(target_arch = "wasm32")]
mod soundscape_wasm;
mod tour_atmosphere;
mod vocalization;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_guilds;

#[cfg(target_arch = "wasm32")]
pub(crate) use audio_wasm::sync_audio_listener_pose_6dof;
#[cfg(target_arch = "wasm32")]
pub(crate) use soundscape_wasm::set_bush_soundscape;
pub use card_renderer::render_species_card_html_with_lens;
#[cfg(not(target_arch = "wasm32"))]
pub use entry::InstanceState64;
pub use entry::SpeciesCatalogEntry;
pub use fauna_fsm::{evaluate_fauna_behavior, FaunaBehaviorState, LocomotionClass};
#[cfg(target_arch = "wasm32")]
pub(crate) use field_guide_wasm::{
    current_time_of_day, discovery_badge_text, focus_species_in_world, mark_species_discovered,
    set_current_time_of_day, set_field_guide_filter, species_count_loaded, sync_field_guide_ui,
};
#[cfg(not(target_arch = "wasm32"))]
pub use field_guide_stub::{hydrate_entries, hydrate_entries_with_placements};
#[cfg(target_arch = "wasm32")]
pub use field_guide_wasm::{hydrate_entries, hydrate_entries_with_placements};
pub use flora_kinematics::{
    evaluate_flora_wind_sway, evaluate_guild_cohort_deflection, guild_cohort_descriptor,
};
#[cfg(target_arch = "wasm32")]
pub(super) use instrument_panel::{controls, install};
pub use rhizosphere_lens::{
    admit_rhizosphere_buffers, admit_rhizosphere_buffers_verified, clear_rhizosphere_buffers,
    compute_rhizosphere_layers, format_rhizosphere_emf_readout, record_rhizosphere_missing,
    rhizosphere_buffer_status, DecodedRhizosphereBuffers, RhizosphereBufferStatus,
    RhizosphereEmfReadout, RhizosphereLayerPlan, RhizosphereLensState,
    RhizosphereTelemetrySnapshot, RHIZOSPHERE_CUTAWAY_OPACITY,
};
pub use tour_atmosphere::{
    evaluate_ephemeris_atmosphere, evaluate_ephemeris_atmosphere_tuned, find_tour_stop,
    format_streaming_status_pill, resolve_atmosphere_for_altitude, AtmosphereLightingSpec,
    AtmosphereVibeTuning, BitemporalStrataClock, EcologicalTourStop, TimeOfDayPreset,
    COTTER_DEFAULT_LAT_DEG, COTTER_DEFAULT_LON_DEG, ECOLOGICAL_TOUR_STOPS,
};
pub use vocalization::{is_audio_opt_in_granted, set_audio_opt_in, vocalize_species_call};

#[cfg(not(target_arch = "wasm32"))]
mod field_guide_stub {
    use super::{InstanceState64, SpeciesCatalogEntry};

    pub fn hydrate_entries(_entries: Vec<SpeciesCatalogEntry>) {}
    pub fn hydrate_entries_with_placements(
        _entries: Vec<SpeciesCatalogEntry>,
        _placements: Vec<(String, String, InstanceState64, [f32; 3])>,
    ) {
    }
}
