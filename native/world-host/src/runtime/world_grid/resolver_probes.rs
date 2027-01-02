// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Evaluates all 5 canonical functions in `data/ewm/ontologies/environment-resolver.vibe`
//! (`resolve_scale_level`, `resolve_neutral_tile_archetype`, `resolve_emf_surface`,
//! `validate_social_patch_gate`, `validate_burrow_flood_gate`) for `WorldGridBootReceipt`.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Evaluated boot-time probes covering all 5 functions in `environment-resolver.vibe`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EnvironmentResolverProbes {
    pub scale_near: Option<Value>,
    pub scale_clipmap: Option<Value>,
    pub river_tile: Option<Value>,
    pub lake_tile: Option<Value>,
    pub bay_tile: Option<Value>,
    pub coast_tile: Option<Value>,
    pub coast_emf: Option<Value>,
    pub social_gate_ok: Option<Value>,
    pub social_gate_grief_blocked: Option<Value>,
    pub burrow_gate: Option<Value>,
}

/// Evaluate all 5 `environment-resolver.vibe` functions against `host` (`PoetSnapshot`).
#[cfg(feature = "qualia-runtime")]
pub fn evaluate_environment_resolver_probes(
    host: &mut qualia_poet_host::PoetSnapshot,
    vibe_src: &str,
) -> EnvironmentResolverProbes {
    let eval = |host: &mut qualia_poet_host::PoetSnapshot, fn_name: &str, args: &[Value]| {
        crate::policy::evaluate(host, vibe_src, fn_name, args).ok()
    };

    let scale_near = eval(host, "resolve_scale_level", &[json!(5.0)]);
    let scale_clipmap = eval(host, "resolve_scale_level", &[json!(120.0)]);

    // Layer 1 neutral 30 cm base-tile morphology probes across river, lake, bay, and coastline.
    let river_tile = eval(
        host,
        "resolve_neutral_tile_archetype",
        &[
            json!(3.5),
            json!(0.0),
            json!(0.40),
            json!("river"),
            json!(false),
            json!(false),
            json!(0.0),
            json!(false),
        ],
    );
    let lake_tile = eval(
        host,
        "resolve_neutral_tile_archetype",
        &[
            json!(2.5),
            json!(0.0),
            json!(0.05),
            json!("lake"),
            json!(false),
            json!(false),
            json!(0.0),
            json!(false),
        ],
    );
    let bay_tile = eval(
        host,
        "resolve_neutral_tile_archetype",
        &[
            json!(1.5),
            json!(0.0),
            json!(0.08),
            json!("bay"),
            json!(false),
            json!(false),
            json!(0.0),
            json!(false),
        ],
    );
    let coast_tile = eval(
        host,
        "resolve_neutral_tile_archetype",
        &[
            json!(48.0),
            json!(0.0),
            json!(0.0),
            json!("coastline"),
            json!(false),
            json!(false),
            json!(0.0),
            json!(false),
        ],
    );

    // Layer 2+3 soil/benthic horizon & .emf spectral surface profile probe.
    let coast_emf = eval(
        host,
        "resolve_emf_surface",
        &[
            json!("SubstrateCoastalQuartzSand"),
            json!("coastline"),
            json!(0.05),
            json!(0.0),
            json!(0.45),
            json!(0.20),
            json!(false),
        ],
    );

    // Fail-closed social-patch isoperimetric compactness + consent + attribution gates.
    let social_gate_ok = eval(
        host,
        "validate_social_patch_gate",
        &[json!(16.0), json!(16.0), json!(true), json!(true), json!(true)],
    );
    let social_gate_grief_blocked = eval(
        host,
        "validate_social_patch_gate",
        &[json!(4.0), json!(40.0), json!(true), json!(true), json!(true)],
    );

    // Fail-closed biogenic burrow / ant-nest dry-chamber clearance above water table.
    let burrow_gate = eval(
        host,
        "validate_burrow_flood_gate",
        &[json!(462.40), json!(461.50), json!(5.2)],
    );

    EnvironmentResolverProbes {
        scale_near,
        scale_clipmap,
        river_tile,
        lake_tile,
        bay_tile,
        coast_tile,
        coast_emf,
        social_gate_ok,
        social_gate_grief_blocked,
        burrow_gate,
    }
}
