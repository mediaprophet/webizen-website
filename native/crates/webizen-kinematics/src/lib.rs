// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//!
//! Pure-Rust deterministic kinematics crate for Webizen open-world touring rigs,
//! chase/cockpit cameras, 28-joint `SKL2` human explorer posture & IK,
//! peaceful ambient wildlife avoidance, camera spring-arm occlusion, and
//! multi-regime craft propulsion (`L1` -> `L0`).

#![forbid(unsafe_code)]
pub mod camera_boundary;
pub mod character;
pub mod collision_slide;
pub mod propulsion;
pub mod vehicle;
pub mod vehicle_camera;
pub mod wildlife_yield;
