//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[cfg(any(test, all(target_arch = "wasm32", feature = "qualia-runtime")))]
use super::super::instances::Placement;
#[cfg(any(test, all(target_arch = "wasm32", feature = "qualia-runtime")))]
use super::geometry::{deterministic_phase_from_id, quat_yaw_pitch_roll};
#[cfg(any(test, all(target_arch = "wasm32", feature = "qualia-runtime")))]
use super::live_runtime::PhysicsTickDelta;
#[cfg(any(test, all(target_arch = "wasm32", feature = "qualia-runtime")))]
use super::types::TREE_BREEZE_AMPLITUDE_RAD;

#[cfg(any(test, all(target_arch = "wasm32", feature = "qualia-runtime")))]
#[inline]
fn extract_yaw_from_quat(q: [f64; 4]) -> f64 {
    // Recover Y-axis heading yaw (`[0, sin(yaw/2), 0, cos(yaw/2)]`) while discarding prior frame's small wave/wind pitch & roll.
    let siny_cosp = 2.0 * (q[3] * q[1] + q[0] * q[2]);
    let cosy_cosp = 1.0 - 2.0 * (q[0] * q[0] + q[1] * q[1]);
    siny_cosp.atan2(cosy_cosp)
}

#[cfg(any(test, all(target_arch = "wasm32", feature = "qualia-runtime")))]
#[inline]
fn apply_pose_if_changed(
    p: &mut Placement,
    next_translation: [f64; 3],
    next_rotation: [f64; 4],
) -> bool {
    const EPS: f64 = 1.0e-4;
    let mut moved = false;
    for i in 0..3 {
        if next_translation[i].is_finite() && (p.translation[i] - next_translation[i]).abs() > EPS {
            p.translation[i] = next_translation[i];
            moved = true;
        }
    }
    // Handle quaternion double-cover (`q` vs `-q`) so sign flips alone don't trigger false dirty flushes.
    let dot = p.rotation[0] * next_rotation[0]
        + p.rotation[1] * next_rotation[1]
        + p.rotation[2] * next_rotation[2]
        + p.rotation[3] * next_rotation[3];
    let aligned_rot = if dot < 0.0 {
        [
            -next_rotation[0],
            -next_rotation[1],
            -next_rotation[2],
            -next_rotation[3],
        ]
    } else {
        next_rotation
    };
    for i in 0..4 {
        if aligned_rot[i].is_finite() && (p.rotation[i] - aligned_rot[i]).abs() > EPS {
            p.rotation = aligned_rot;
            moved = true;
            break;
        }
    }
    moved
}

#[cfg(any(test, all(target_arch = "wasm32", feature = "qualia-runtime")))]
fn classify_riparian_sway_species<'a>(asset_id: &'a str, asset_url: &'a str) -> Option<&'static str> {
    if asset_id.contains("eucalyptus-camaldulensis") || asset_url.contains("eucalyptus-camaldulensis")
    {
        Some("eucalyptus-camaldulensis")
    } else if asset_id.contains("casuarina-cunninghamiana")
        || asset_id.contains("she-oak")
        || asset_url.contains("casuarina-cunninghamiana")
    {
        Some("casuarina-cunninghamiana")
    } else if asset_id.contains("acacia-dealbata") || asset_url.contains("acacia-dealbata") {
        Some("acacia-dealbata")
    } else {
        None
    }
}

#[cfg(any(test, all(target_arch = "wasm32", feature = "qualia-runtime")))]
fn is_pontoon_asset(asset_id: &str, asset_url: &str) -> bool {
    asset_id == "river-pontoon"
        || asset_id == "cotter-river-pontoon"
        || asset_id.contains("river-pontoon")
        || asset_url.contains("/river-pontoon/")
}

#[cfg(any(test, all(target_arch = "wasm32", feature = "qualia-runtime")))]
pub(super) fn apply_delta_to_asset_placements(
    delta: &PhysicsTickDelta,
    asset_id: &str,
    asset_url: &str,
    placements: &mut [Placement],
) -> bool {
    let mut any_changed = false;
    let is_pontoon = is_pontoon_asset(asset_id, asset_url);
    let sway_species = classify_riparian_sway_species(asset_id, asset_url);

    let wind = (delta.wind_mps.max(0.0) as f64).min(38.0);
    let t = delta.time_s;
    let gust_amp = if wind > 1.0e-3 {
        (TREE_BREEZE_AMPLITUDE_RAD * (wind / 5.5)).clamp(TREE_BREEZE_AMPLITUDE_RAD * 0.35, 0.095)
    } else {
        TREE_BREEZE_AMPLITUDE_RAD
    };
    let steady_lean = (wind * 0.0026).clamp(0.0, 0.075);

    for p in placements.iter_mut() {
        // Never pull epoch-stowed (`y <= -100 m`) placements above ground!
        if p.translation[1] <= -100.0 {
            continue;
        }

        // 1. Exact instance ID match (covers seeded pontoon, exact trees, moored yield, fractured rails).
        if let Some(upd) = delta
            .updated_placements
            .iter()
            .find(|u| u.id == p.id || (is_pontoon && (u.id == "river-pontoon" && p.id == "cotter-river-pontoon")))
        {
            if is_pontoon && p.id != upd.id {
                let yaw = extract_yaw_from_quat(p.rotation);
                let rot = quat_yaw_pitch_roll(
                    yaw,
                    delta.pontoon_wave_pitch_roll[0],
                    delta.pontoon_wave_pitch_roll[1],
                );
                let next_t = [p.translation[0], upd.translation[1], p.translation[2]];
                any_changed |= apply_pose_if_changed(p, next_t, rot);
            } else {
                any_changed |= apply_pose_if_changed(p, upd.translation, upd.rotation);
            }
            continue;
        }

        // 2. Real scene pontoon asset placements (`"river-pontoon"` / `"cotter-river-pontoon"`):
        // apply live river wave heave + load sink (`pontoon_body_y`) and wave pitch/roll!
        if is_pontoon {
            if let Some(py) = delta.pontoon_body_y {
                let yaw = extract_yaw_from_quat(p.rotation);
                let rot = quat_yaw_pitch_roll(
                    yaw,
                    delta.pontoon_wave_pitch_roll[0],
                    delta.pontoon_wave_pitch_roll[1],
                );
                let next_t = [p.translation[0], py, p.translation[2]];
                any_changed |= apply_pose_if_changed(p, next_t, rot);
            }
            continue;
        }

        // 3. Real scene riparian `RootedSway` tree placements (`eucalyptus-camaldulensis`,
        // `casuarina-cunninghamiana`, `acacia-dealbata`): preserve authored `(x, y, z)` and yaw
        // while applying deterministic phase-desynchronized wind sway & contact sway tilt!
        if let Some(species_slug) = sway_species {
            let phase = deterministic_phase_from_id(&p.id);
            let freq_scale = match species_slug {
                "acacia-dealbata" => 1.24,
                "casuarina-cunninghamiana" => 1.08,
                _ => 0.92,
            };
            let mut pitch = steady_lean + gust_amp * (t * 1.35 * freq_scale + phase).sin();
            let mut roll = 0.65 * gust_amp * (t * 0.98 * freq_scale + phase * 1.33).cos();
            if let Some((_, angle, dir_xz)) = delta
                .species_contact_sway
                .iter()
                .find(|(s, _, _)| s == species_slug)
            {
                pitch += angle * dir_xz[1] * 0.35;
                roll -= angle * dir_xz[0] * 0.35;
            }
            let yaw = extract_yaw_from_quat(p.rotation);
            let rot = quat_yaw_pitch_roll(yaw, pitch, roll);
            let cur_t = p.translation;
            any_changed |= apply_pose_if_changed(p, cur_t, rot);
        }
    }

    any_changed
}

/// Apply live pontoon wave heave/pitch/roll and wind-scaled riparian `RootedSway` rotations to
/// matching scene `assets`, returning `true` whenever at least one placement moved by `> 1e-4`
/// so `play.rs` flushes updated instance records to the GPU (`WP-38`).
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(crate) fn apply_physics_placements_to_assets(
    delta: &PhysicsTickDelta,
    assets: &mut [super::super::Asset],
) -> bool {
    let mut dirty = false;
    for asset in assets.iter_mut() {
        if asset.placements.is_empty() {
            continue;
        }
        dirty |= apply_delta_to_asset_placements(
            delta,
            &asset.id,
            &asset.url,
            &mut asset.placements,
        );
    }
    dirty
}
