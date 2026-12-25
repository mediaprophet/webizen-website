//! Unified `SE(3)` Quaternion-SLERP Camera Transition Director (`WP-42` / `WP-34`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Eliminates single-frame camera hard-cuts across mode transitions
//! (`ObserveOrbit <-> WalkExplore <-> FlyGlide <-> DriveVehicle`) and perspective
//! switches (`1st-Person <-> 3rd-Person` `V`-key) by blending camera `eye` along a
//! C1 cubic smoothstep (`3u^2 - 2u^3`) and camera orientation via shortest-arc
//! unit-quaternion SLERP (`dot < 0 -> negate q1`), honouring `prefers-reduced-motion`
//! (`0 ms` instant snap when `reduced_motion == true`).

mod director;
mod math;

#[cfg(test)]
mod tests;

pub use director::{
    begin_mode_transition, is_transition_active,
};
#[cfg(feature = "qualia-runtime")]
pub use director::{apply_pose_with_transition, capture_portal_pose};
pub use math::{
    orbit_camera_to_pose_6dof, DEFAULT_TRANSITION_DURATION_MS,
};
