// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Webizen world-host: platform-neutral QualiaDB/Vibe core + Anvil/Etalon/:4242 bridge
//! with thin `wasm32` browser DOM/WebGPU fallback entrypoint.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

#![recursion_limit = "256"]

#[cfg(feature = "qualia-runtime")]
pub mod graph;
pub mod boot_policy;
pub mod camera_boundary {
    pub use webizen_kinematics::camera_boundary::*;
}
mod cartridge_bridge;
pub mod native_accelerator;
pub mod propulsion {
    pub use webizen_kinematics::propulsion::*;
}
#[cfg(feature = "qualia-runtime")]
pub mod policy;
pub mod port_4242_bridge;
pub mod port_4242_offload_r4;
#[cfg(feature = "qualia-runtime")]
pub mod proof;
pub mod qecp_signatures;
#[cfg(feature = "qualia-runtime")]
pub(crate) mod terrain_grid;

/// Install `aws-lc-rs` (with hybrid post-quantum `X25519MLKEM768` TLS 1.3 key exchange)
/// as the process-wide `rustls` crypto provider on native targets.
#[cfg(not(target_arch = "wasm32"))]
pub fn install_native_tls_provider() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
mod runtime;

#[cfg(any(all(test, not(target_arch = "wasm32")), not(feature = "qualia-runtime")))]
#[allow(unused_imports)]
pub(crate) use pack_host as runtime;

#[cfg(any(all(test, not(target_arch = "wasm32")), not(feature = "qualia-runtime")))]
#[path = "runtime"]
pub mod pack_host {
    #[allow(unused_imports)]
    pub(crate) use crate::cartridge_bridge::*;
    #[cfg(feature = "qualia-runtime")]
    #[allow(unused_imports)]
    pub(crate) use crate::terrain_grid::{
        clear_active_terrain, live_terrain_normal_at, register_terrain_height_grid_from_10d,
        sample_active_terrain_height,
    };
    pub mod activity;
    pub mod admission;
    pub mod anvil_output_guard;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod camera_director;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod catalog;
    pub use webizen_kinematics::character;
    pub mod chunk_loader;
    pub mod civics_sim;
    #[cfg(all(test, not(target_arch = "wasm32"), feature = "qualia-runtime"))]
    #[path = "textures/emf_rgba.rs"]
    pub mod emf_rgba_tests;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod consent;
    pub mod dynamic_world;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod epistemic_grid;
    #[cfg(feature = "qualia-runtime")]
    pub mod ethology;
    pub mod federation;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod gis_ingest;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod gis_join;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod gis_layers;
    #[cfg(all(test, not(target_arch = "wasm32"), feature = "qualia-runtime"))]
    #[path = "hmc_zone_loader"]
    pub mod hmc_zone_loader {
        mod directory_probe;
        mod policy;
        mod range_planner;
        mod types;

        pub const MAX_HMC_INDEX_BYTES: usize = 512 * 1024;
        pub const MAX_Q42_ENTRY_BYTES: usize = 2 * 1024 * 1024;
        pub const MAX_VIBE_ENTRY_BYTES: usize = 512 * 1024;
        pub const MAX_10D_ENTRY_BYTES: usize = 24 * 1024 * 1024;
        pub const MAX_FULL_EMF_ENTRY_BYTES: usize = 6 * 1024 * 1024;
        pub const EMF_HEADER_PREFIX_BYTES: u64 = 256;
        pub const MAX_UNRANGED_HTTP200_FALLBACK_BYTES: u64 = 2 * 1024 * 1024;
        pub const DEFAULT_INLINE_EPSILON_RELATIVE: f64 = 78.4;
        pub const DEFAULT_INLINE_CONDUCTIVITY_S_PER_M: f64 = 0.012;
    }
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod hyg_star_dome;
    #[cfg(all(test, not(target_arch = "wasm32"), feature = "qualia-runtime"))]
    pub mod instances {
        #[path = "types.rs"]
        mod types;
        pub use types::Placement;
    }
    pub mod journal;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod knowledge;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod locomotion;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod macros;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod ocs_frames;
    #[cfg(all(test, feature = "qualia-runtime"))]
    #[path = "play/physics/mod.rs"]
    pub mod play_physics;
    #[cfg(all(test, feature = "qualia-runtime"))]
    #[path = "play/vehicles/mod.rs"]
    pub mod play_vehicles;
    #[cfg(feature = "qualia-runtime")]
    pub mod plenum_actor;
    pub use webizen_plenum::plenum_render_governor;
    #[cfg(feature = "qualia-runtime")]
    pub mod plenum_choreography;
    #[cfg(feature = "qualia-runtime")]
    pub mod plenum_world;
    #[cfg(feature = "qualia-runtime")]
    pub mod plenum_events;
    pub use webizen_plenum::plenum_safety;
    pub use webizen_plenum::plenum_world_expansion;
    pub mod rdf_diagnostics;
    pub mod render_policy;
#[cfg(feature = "qualia-runtime")]
pub mod rigging;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod space_taxi;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod stellar_octree;
    #[cfg(all(test, not(target_arch = "wasm32"), feature = "qualia-runtime"))]
    #[path = "stream"]
    pub mod stream {
        pub mod selection {
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub enum LodLevel {
                Lod0 = 0,
                Lod1 = 1,
                Lod2 = 2,
            }

            #[derive(Clone, Debug, PartialEq, Eq)]
            pub struct AdmittedAssetReceipt {
                pub sha256: String,
                pub byte_len: usize,
                pub uploaded: bool,
            }

            #[path = "planner.rs"]
            mod planner;
            pub use planner::select_lod_for_distance;
        }
        pub mod hmc_chunk_streamer {
            use crate::runtime::terrain_splats::FoliagePresetKind;

            pub(crate) struct HostTestStreamer;

            impl HostTestStreamer {
                pub(crate) fn foliage_preset_for(&self, slot_id: &str) -> FoliagePresetKind {
                    let l = slot_id.to_ascii_lowercase();
                    if l.contains("grass") || l.contains("tussock") || l.contains("sedge") {
                        FoliagePresetKind::TussockGrass
                    } else if l.contains("fern") {
                        FoliagePresetKind::TreeFernFrond
                    } else {
                        FoliagePresetKind::EucalyptCanopy
                    }
                }
            }

            pub(crate) fn with_hmc_streamer<R>(f: impl FnOnce(&HostTestStreamer) -> R) -> R {
                f(&HostTestStreamer)
            }
        }
        pub(crate) mod slot_sync;
        mod slot_sync_celestial {
            use super::slot_sync_materials::SlotMeshData;
            pub(super) fn condition_celestial_or_spacecraft_mesh(
                _mesh: &mut SlotMeshData,
                _slot_id: &str,
            ) -> bool {
                false
            }
        }
        pub(crate) mod slot_sync_materials;
        pub mod species_lod {
            pub const CATCHMENT_ROADS_ID: &str = "catchment-roads";
        }
    }
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod terrain_splats;
    #[cfg(all(test, not(target_arch = "wasm32"), feature = "qualia-runtime"))]
    pub mod textures {
        pub(crate) fn is_texture_resident(_digest: &[u8; 32]) -> bool {
            false
        }
        pub(crate) fn read_txvr_texture_hints(
            bytes: &[u8],
        ) -> Vec<qualia_core_db::render::portal_load_10d::TextureVariantHintRecord> {
            qualia_core_db::render::portal_load_10d::read_10d_txvr_hints(bytes)
        }
    }
    #[cfg(all(test, not(target_arch = "wasm32"), feature = "qualia-runtime"))]
    #[path = "instruments/species/tour_atmosphere.rs"]
    pub mod tour_atmosphere_tests;
    pub use webizen_kinematics::vehicle;
    pub mod verified_digest;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod water;
    #[cfg(all(test, feature = "qualia-runtime"))]
    pub mod world_grid;

    #[cfg(all(test, not(target_arch = "wasm32")))]
    #[test]
    fn native_rustls_aws_lc_rs_prefers_x25519_mlkem768() {
        super::install_native_tls_provider();
        super::install_native_tls_provider();
        let provider = rustls::crypto::aws_lc_rs::default_provider();
        assert!(!provider.kx_groups.is_empty());
        assert_eq!(
            provider.kx_groups[0].name(),
            rustls::NamedGroup::X25519MLKEM768
        );
    }

    #[cfg(all(test, not(target_arch = "wasm32"), feature = "qualia-runtime"))]
    #[test]
    fn canonical_lush_woodland_water_hmc_passes_bundle_10d_and_q42_admission() {
        let candidates = [
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../eco-intent/cotter-bend-river/dist/variants/lush-woodland-water.hmc"),
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../intenteco/cotter-bend-river/dist/variants/lush-woodland-water.hmc"),
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../../intenteco/cotter-bend-river/dist/variants/lush-woodland-water.hmc"),
        ];
        let hmc_path = candidates
            .into_iter()
            .find(|p| p.exists())
            .expect("cotter-bend-river lush-woodland-water.hmc sibling repo present");
        let raw = std::fs::read(&hmc_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", hmc_path.display()));
        assert_eq!(&raw[..4], b"QBDL");
        let bundle = qualia_core_db::bundle::BundleReader::parse(&raw).expect("valid QBDL .hmc");
        for entry in bundle.entries() {
            assert!(
                bundle.verify_entry(&entry.key),
                "SHA-256 mismatch on {}",
                entry.key
            );
        }
        let geom = bundle
            .get("geometry/water-surface.10d")
            .expect("geometry/water-surface.10d present");
        let mesh = qualia_core_db::render::compile_10d::decode_10d_mesh(geom)
            .expect("valid Holographic 10D v2 water surface");
        assert!(mesh.positions.len() >= 2567, "upgraded water mesh verts={}", mesh.positions.len());
        assert!(mesh.triangles.len() >= 4800, "upgraded water mesh tris={}", mesh.triangles.len());
        let q42 = bundle
            .get("ontology/hydrology.q42")
            .expect("ontology/hydrology.q42 present");
        let vol = qualia_core_db::q42::q42_volume::WasmSliceQ42Reader::open(q42)
            .expect("valid Q42VOL v4 hydrology graph");
        assert_eq!(vol.version(), 4);
        assert!(vol.collect_all_quins().expect("quins").len() >= 100);
        let emf = bundle
            .get("fields/water-optics.emf")
            .expect("fields/water-optics.emf present");
        assert_eq!(&emf[..8], b"Q42EMF64");

        // Verify Q42EMF64 v4 wave-optics admission into PortalWaterState + upgraded online viewport shaders:
        let mut water_state = qualia_core_db::render::portal_water_state::PortalWaterState::default();
        water_state
            .set_profile("eucalyptus_blackwater")
            .expect("valid eucalyptus_blackwater profile");
        let emf_receipt = water_state
            .admit_emf_optics_envelope(emf)
            .expect("valid Q42EMF64 v4 water-optics.emf envelope");
        assert_eq!(emf_receipt.entry_count, 32);
        assert_eq!(emf_receipt.total_records, 32 * 512);
        assert!(emf_receipt.derived_temp_c > 20.0 && emf_receipt.derived_temp_c < 30.0);
        assert!(qualia_core_db::shaders::viewport::MESH_WGSL.contains("prospect_tau4"));
        assert!(qualia_core_db::shaders::viewport::SKY_WGSL.contains("wyman_cie1931_xyz"));
        assert!(qualia_core_db::shaders::viewport::TEMPORAL_RESOLVE_WGSL.contains("scene_is_cie_xyz"));
    }
}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
fn native_4242_already_active() -> bool {
    let Some(win) = web_sys::window() else {
        return false;
    };
    let Ok(bridge) = js_sys::Reflect::get(&win, &JsValue::from_str("__webizenNative4242")) else {
        return false;
    };
    if bridge.is_null() || bridge.is_undefined() {
        return false;
    }
    let mode = js_sys::Reflect::get(&bridge, &JsValue::from_str("executionMode"))
        .ok()
        .and_then(|v| v.as_string());
    let fallback = js_sys::Reflect::get(&bridge, &JsValue::from_str("wasmFallbackActive"))
        .ok()
        .and_then(|v| v.as_bool());
    mode.as_deref() == Some("native-connected") && fallback == Some(false)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn select_accelerator_plan_json(probe_json: &str) -> Result<String, JsValue> {
    let input: native_accelerator::AcceleratorProbeInput = serde_json::from_str(probe_json)
        .map_err(|e| JsValue::from_str(&format!("Invalid AcceleratorProbeInput JSON: {e}")))?;
    let plan = native_accelerator::select_accelerator(&input);
    serde_json::to_string(&plan)
        .map_err(|e| JsValue::from_str(&format!("Serialization error: {e}")))
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn reconcile_port_4242_state_json(
    base_url: &str,
    health_json: Option<String>,
    qdnf_json: Option<String>,
    pair_json: Option<String>,
    probe_json: Option<String>,
) -> Result<String, JsValue> {
    let clean_url = port_4242_bridge::validate_loopback_base_url(base_url)
        .map_err(|e| JsValue::from_str(&e))?;
    let health = health_json
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|e| JsValue::from_str(&format!("Invalid health JSON: {e}")))?;
    let qdnf = qdnf_json
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|e| JsValue::from_str(&format!("Invalid qdnf status JSON: {e}")))?;
    let pair = pair_json
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|e| JsValue::from_str(&format!("Invalid pair-session JSON: {e}")))?;
    let probe = match probe_json.as_deref() {
        Some(raw) => serde_json::from_str(raw)
            .map_err(|e| JsValue::from_str(&format!("Invalid probe JSON: {e}")))?,
        None => native_accelerator::AcceleratorProbeInput::default(),
    };
    let state = port_4242_bridge::reconcile_discovery(
        &clean_url,
        health,
        qdnf,
        pair,
        &probe,
        None,
    );
    serde_json::to_string(&state)
        .map_err(|e| JsValue::from_str(&format!("Serialization error: {e}")))
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
async fn fetch_loopback_json_text(
    url: &str,
    method: &str,
    json_body: Option<&str>,
) -> Option<String> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    let win = web_sys::window()?;
    let controller = web_sys::AbortController::new().ok()?;
    let signal = controller.signal();
    let ctrl_clone = controller.clone();
    let timeout_cb = Closure::once(move || {
        ctrl_clone.abort();
    });
    let timer_id = win
        .set_timeout_with_callback_and_timeout_and_arguments_0(
            timeout_cb.as_ref().unchecked_ref(),
            600,
        )
        .ok();
    timeout_cb.forget();

    let init = web_sys::RequestInit::new();
    init.set_method(method);
    init.set_mode(web_sys::RequestMode::Cors);
    init.set_signal(Some(&signal));
    if let Some(body) = json_body {
        if let Ok(headers) = web_sys::Headers::new() {
            let _ = headers.set("Content-Type", "application/json");
            init.set_headers(&headers);
        }
        init.set_body(&JsValue::from_str(body));
    }
    let req = web_sys::Request::new_with_str_and_init(url, &init).ok()?;
    let resp_val = JsFuture::from(win.fetch_with_request(&req)).await.ok();
    if let Some(id) = timer_id {
        win.clear_timeout_with_handle(id);
    }
    let resp: web_sys::Response = resp_val?.dyn_into().ok()?;
    if !resp.ok() {
        return None;
    }
    let text_val = JsFuture::from(resp.text().ok()?).await.ok()?;
    text_val.as_string()
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
async fn probe_port_4242_pure_rust() {
    let Some(win) = web_sys::window() else {
        return;
    };
    if let Ok(existing) = js_sys::Reflect::get(&win, &JsValue::from_str("__webizenNative4242")) {
        if !existing.is_null() && !existing.is_undefined() {
            return;
        }
    }
    let loc = win.location();
    let search = loc.search().unwrap_or_default();
    let explicit_anvil = search.contains("anvil=1") || search.contains("peer4242=1");
    let base = port_4242_bridge::DEFAULT_DAEMON_BASE_URL;
    let health = if explicit_anvil {
        fetch_loopback_json_text(&format!("{base}/health"), "GET", None)
            .await
            .and_then(|raw| serde_json::from_str(&raw).ok())
    } else {
        None
    };
    let (qdnf, pair) = if health.is_some() {
        let q = fetch_loopback_json_text(&format!("{base}/qdnf/status"), "GET", None)
            .await
            .and_then(|raw| serde_json::from_str(&raw).ok());
        let origin_str = loc.origin().unwrap_or_else(|_| "http://127.0.0.1".into());
        let req_payload = serde_json::to_string(&port_4242_bridge::PairSessionRequest::for_webizen(
            origin_str,
            "webizen-world-host",
            "boot",
        ))
        .unwrap_or_else(|_| "{}".into());
        let p = fetch_loopback_json_text(
            &format!("{base}/qdnf/pair-session"),
            "POST",
            Some(&req_payload),
        )
        .await
        .and_then(|raw| serde_json::from_str(&raw).ok());
        (q, p)
    } else {
        (None, None)
    };
    let probe = native_accelerator::AcceleratorProbeInput {
        webgpu_available: true,
        webgl2_available: true,
        ..Default::default()
    };
    let state = port_4242_bridge::reconcile_discovery(base, health, qdnf, pair, &probe, None);
    if let Ok(json_str) = serde_json::to_string(&state) {
        if let Ok(js_obj) = js_sys::JSON::parse(&json_str) {
            let _ = js_sys::Reflect::set(&win, &JsValue::from_str("__webizenNative4242"), &js_obj);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn sync_wasm_cartridge_deck_state() {
    #[cfg(feature = "qualia-runtime")]
    {
        runtime::play::set_cartridge_pin_map(cartridge_bridge::cartridge_pin_map_snapshot());
        runtime::play::set_cartridge_origin_wgs84(cartridge_bridge::cartridge_origin_wgs84());
    }
    if let Some(win) = web_sys::window() {
        let raw = cartridge_bridge::list_mounted_cartridges_json();
        if let Ok(parsed) = js_sys::JSON::parse(&raw) {
            let _ = js_sys::Reflect::set(&win, &JsValue::from_str("__webizenCartridgeDeck"), &parsed);
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn list_mounted_cartridges_json() -> String {
    cartridge_bridge::list_mounted_cartridges_json()
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn eject_cartridge(cartridge_id: &str) -> Result<String, JsValue> {
    let out = cartridge_bridge::eject_cartridge_by_id(cartridge_id)
        .map_err(|e| JsValue::from_str(&e))?;
    sync_wasm_cartridge_deck_state();
    Ok(out)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn mount_cartridge_bytes(name: &str, bytes: &[u8]) -> Result<String, JsValue> {
    let info = cartridge_bridge::mount_cartridge_raw_bytes(name, bytes)
        .map_err(|e| JsValue::from_str(&e))?;
    let out = if info.kind == webizen_cartridge::ContainerKind::YamlLdQ42.as_str()
        || info.kind == webizen_cartridge::ContainerKind::CborLd.as_str()
        || info.kind == webizen_cartridge::ContainerKind::CartridgeManifestJson.as_str()
    {
        let receipt = cartridge_bridge::mount_cartridge_manifest_bytes(
            bytes,
            &format!("api:{name}"),
            true,
        )
        .map_err(|e| JsValue::from_str(&e))?;
        serde_json::to_string(&receipt).map_err(|e| JsValue::from_str(&e.to_string()))?
    } else {
        serde_json::to_string(&info).map_err(|e| JsValue::from_str(&e.to_string()))?
    };
    sync_wasm_cartridge_deck_state();
    Ok(out)
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
#[wasm_bindgen]
pub async fn mount_cartridge_url(url: String) -> Result<String, JsValue> {
    let norm = if url.starts_with('/') && !url.starts_with("//") && !url.contains("..") {
        url
    } else {
        return Err(JsValue::from_str("Invalid same-origin cartridge URL"));
    };
    let win = web_sys::window().ok_or_else(|| JsValue::from_str("No browser window"))?;
    let resp_val = wasm_bindgen_futures::JsFuture::from(win.fetch_with_str(&norm)).await?;
    let resp: web_sys::Response = wasm_bindgen::JsCast::dyn_into(resp_val)?;
    if !resp.ok() {
        return Err(JsValue::from_str(&format!(
            "Cartridge fetch failed ({}): {norm}",
            resp.status()
        )));
    }
    let ab = wasm_bindgen_futures::JsFuture::from(resp.array_buffer()?).await?;
    let raw = js_sys::Uint8Array::new(&ab).to_vec();
    mount_cartridge_bytes(&norm, &raw)
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&format!("PANIC: {info}").into());
    }));
    if native_4242_already_active() {
        return;
    }
    wasm_bindgen_futures::spawn_local(async {
        probe_port_4242_pure_rust().await;
    });
    wasm_bindgen_futures::spawn_local(async {
        if let Err(error) = runtime::boot().await {
            runtime::fail(&error);
        }
    });
}
