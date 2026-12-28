// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! "Dismount Anywhere" (`E`/`F`) exact 3D parked-pose persistence + `on_vehicle_exit` IK reset
//! integration hook for `w4-sota10` (`REQ-SIM-02`, `REQ-RIG-02`).

use serde::Serialize;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Exact persisted 3D world pose of a parked vehicle (never teleported back to camp).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ParkedVehiclePose {
    pub rig_id: String,
    pub rig_class: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
    pub steer_rad: f64,
    pub wheel_spin_rad: [f32; 4],
    pub trailer_present: bool,
    pub trailer_hitched: bool,
    pub trailer_pose: Option<[f64; 6]>, // [x, y, z, yaw, pitch, roll]
    pub camp_deployed: bool,
    pub parked_on_road: bool,
}

/// Integration event emitted on every vehicle exit (`E`/`F`) so `w4-sota10` resets all 13
/// Explorer IK joints (explicitly including `head` -> identity rest pose).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct VehicleExitEvent {
    pub seq: u64,
    pub rig_id: String,
    pub parked_pose: ParkedVehiclePose,
    pub walker_exit_pos: [f64; 3],
    pub walker_exit_yaw: f32,
    pub reset_all_13_ik_joints_including_head: bool,
}

/// Registry storing every dismounted vehicle at its exact parked 3D pose across the world.
#[derive(Clone, Debug, Default)]
pub struct ParkedVehicleRegistry {
    pub parked: BTreeMap<String, ParkedVehiclePose>,
    pub last_exit: Option<VehicleExitEvent>,
    pub exit_seq: u64,
}

impl ParkedVehicleRegistry {
    pub fn record_parked(
        &mut self,
        pose: ParkedVehiclePose,
        walker_exit_pos: [f64; 3],
        walker_exit_yaw: f32,
    ) -> VehicleExitEvent {
        self.exit_seq = self.exit_seq.saturating_add(1);
        let event = VehicleExitEvent {
            seq: self.exit_seq,
            rig_id: pose.rig_id.clone(),
            parked_pose: pose.clone(),
            walker_exit_pos,
            walker_exit_yaw,
            reset_all_13_ik_joints_including_head: true,
        };
        self.parked.insert(pose.rig_id.clone(), pose);
        self.last_exit = Some(event.clone());
        event
    }

    pub fn get_parked(&self, rig_id: &str) -> Option<&ParkedVehiclePose> {
        self.parked.get(rig_id)
    }

    pub fn parked_count(&self) -> usize {
        self.parked.len()
    }
}

/// Computes a safe driver-side dismount coordinate beside the vehicle (Australian RHD `+right`),
/// falling back to passenger side (`-right`) or aft if driver side drops into deep water.
pub fn compute_safe_dismount_position<G>(
    vehicle_pos: [f64; 3],
    vehicle_yaw: f64,
    min_dry_y: f64,
    ground_at: G,
) -> ([f64; 3], f32)
where
    G: Fn(f64, f64) -> f64,
{
    let right_x = vehicle_yaw.cos();
    let right_z = -vehicle_yaw.sin();
    let fwd_x = -vehicle_yaw.sin();
    let fwd_z = -vehicle_yaw.cos();

    // Candidate offsets: RHD driver side (+1.95 m right), passenger side (-1.95 m left), rear (-3.2 m).
    let candidates = [
        (vehicle_pos[0] + right_x * 1.95, vehicle_pos[2] + right_z * 1.95),
        (vehicle_pos[0] - right_x * 1.95, vehicle_pos[2] - right_z * 1.95),
        (vehicle_pos[0] - fwd_x * 3.2, vehicle_pos[2] - fwd_z * 3.2),
    ];

    for (cx, cz) in candidates {
        let gy = ground_at(cx, cz);
        if gy.is_finite() && gy >= min_dry_y {
            return ([cx, gy, cz], vehicle_yaw as f32);
        }
    }

    let (fx, fz) = candidates[0];
    let gy = ground_at(fx, fz);
    let safe_y = if gy.is_finite() {
        gy.max(min_dry_y)
    } else {
        vehicle_pos[1]
    };
    ([fx, safe_y, fz], vehicle_yaw as f32)
}

thread_local! {
    static VEHICLE_EXIT_STATE: RefCell<VehicleExitHookState> = RefCell::new(VehicleExitHookState::default());
}

#[derive(Default)]
struct VehicleExitHookState {
    registry: ParkedVehicleRegistry,
    pending_for_ik: Option<VehicleExitEvent>,
}

/// Records a vehicle dismount at exact 3D pose and raises the `on_vehicle_exit` hook for `w4-sota10`.
pub fn notify_vehicle_exit(
    pose: ParkedVehiclePose,
    walker_exit_pos: [f64; 3],
    walker_exit_yaw: f32,
) -> VehicleExitEvent {
    let ev = VEHICLE_EXIT_STATE.with(|st| {
        let mut guard = st.borrow_mut();
        let ev = guard
            .registry
            .record_parked(pose, walker_exit_pos, walker_exit_yaw);
        guard.pending_for_ik = Some(ev.clone());
        ev
    });
    #[cfg(target_arch = "wasm32")]
    {
        crate::runtime::rigging::notify_vehicle_exit();
        if let Ok(detail) = serde_json::to_value(&ev) {
            crate::runtime::ui::emit_custom_event("webizen:vehicle-exit", &detail);
        }
    }
    ev
}

/// Consumes the pending `VehicleExitEvent` (for `w4-sota10`'s `reset_explorer_joints_on_vehicle_exit`).
pub fn take_pending_vehicle_exit() -> Option<VehicleExitEvent> {
    VEHICLE_EXIT_STATE.with(|st| st.borrow_mut().pending_for_ik.take())
}

/// Returns `true` if a vehicle exit has not yet been consumed by the IK reset handler.
pub fn on_vehicle_exit_pending() -> bool {
    VEHICLE_EXIT_STATE.with(|st| st.borrow().pending_for_ik.is_some())
}

/// Monotonic vehicle-exit sequence counter (non-destructive peek so multiple listeners can observe).
pub fn peek_vehicle_exit_seq() -> u64 {
    VEHICLE_EXIT_STATE.with(|st| st.borrow().registry.exit_seq)
}

/// Looks up the persisted 3D parked pose for `rig_id` (if dismounted anywhere in the world).
pub fn get_parked_vehicle_pose(rig_id: &str) -> Option<ParkedVehiclePose> {
    VEHICLE_EXIT_STATE.with(|st| st.borrow().registry.get_parked(rig_id).cloned())
}

/// Clears thread-local registry (unit tests).
#[cfg(test)]
pub fn reset_dismount_registry_for_test() {
    VEHICLE_EXIT_STATE.with(|st| *st.borrow_mut() = VehicleExitHookState::default());
}
