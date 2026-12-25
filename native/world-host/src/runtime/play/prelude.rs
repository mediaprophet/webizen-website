//! Shared external imports for `runtime::play` submodules.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

pub(super) use super::super::instances::InstanceState64;
pub(super) use super::super::instruments::species::{
    is_audio_opt_in_granted, render_species_card_html_with_lens, set_audio_opt_in,
    vocalize_species_call, RhizosphereLensState, SpeciesCatalogEntry as InstrumentSpeciesEntry,
};
pub(super) use super::super::locomotion::{current_mode, rhizosphere_xray_active, MovementMode};
pub(super) use super::super::ocs_frames::{
    enu_to_ecef, rebase_to_camera_f32, FloatingOrigin, OcsFrameTree, ScaleRegime, WorldPos64,
};
pub(super) use crate::runtime::dynamic_world::{
    fetch_and_mount_pack, publish_dynamic_world_receipt, DynamicWorldHost, WorldContribution,
};
pub(super) use crate::runtime::vehicle::{
    corridor_height_at, corridor_zone_at, default_corridor_obstacles, CircleObstacle,
    DriveCameraMode, Gear, VehicleDescriptor, VehicleInput, VehicleRig, CAMPSITE_SPAWN_X,
    CAMPSITE_SPAWN_YAW_RAD, CAMPSITE_SPAWN_Z,
};
pub(super) use crate::runtime::vehicle_camera::GtaChaseCamera;
pub(super) use crate::runtime::wildlife_yield::WildlifeFleet;
pub(super) use qualia_core_db::mini_parser::hash_token;
pub(super) use qualia_core_db::q_hash;
pub(super) use qualia_core_db::render::camera::{
    orbit_view_projection_hor_plus, CAMERA_TAN_HALF_FOV, DEFAULT_MIN_HORIZ_FOV_RAD,
};
pub(super) use std::collections::{BTreeMap, BTreeSet};
