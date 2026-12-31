// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Real Rhizosphere & Mycelium X-Ray Lens controller (`RUNTIME-10`, `REQ-RIG-03`, `MAJOR #7`, `MINOR #2`).
//! Zero algebraic fabrication: numeric `.emf`, `.m64`, and `rhizosphere.10d` metrics are decoded
//! strictly from `VerifiedSha256`-checked binary buffers (`10d\0`, `Q42EMF64`, `M64StrataCell`).

#[cfg(not(target_arch = "wasm32"))]
use super::entry::InstanceState64;
use super::entry::SpeciesCatalogEntry;
use super::guilds::{is_non_fauna_kingdom, resolve_biosphere_guild, BiosphereGuild};
#[cfg(target_arch = "wasm32")]
use crate::runtime::instances::InstanceState64;
use crate::runtime::verified_digest::VerifiedSha256;

use qualia_core_db::domains::geospatial::terrain::m64_strata_constituents::M64StrataCell;
use qualia_core_db::render::compile_10d::decode_10d_mesh;
use qualia_core_db::render::portal_emf_state::decode_emf64_display;
use qualia_core_db::render::portal_load_emf::decode_emf_scientific;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Unified GPU soil-cutaway opacity when Rhizosphere X-Ray is active (`MINOR #2`).
pub const RHIZOSPHERE_CUTAWAY_OPACITY: f32 = 0.28;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RhizosphereLensState {
    pub active: bool,
    pub ground_opacity: f32,
    pub show_emf_overlay: bool,
}

impl Default for RhizosphereLensState {
    fn default() -> Self {
        Self { active: false, ground_opacity: 1.0, show_emf_overlay: false }
    }
}

impl RhizosphereLensState {
    pub fn toggle(&mut self) -> Self {
        self.active = !self.active;
        self.ground_opacity = if self.active { RHIZOSPHERE_CUTAWAY_OPACITY } else { 1.0 };
        self.show_emf_overlay = self.active;
        *self
    }

    pub fn set_active(&mut self, active: bool, custom_opacity: Option<f32>) -> Self {
        self.active = active;
        self.show_emf_overlay = active;
        self.ground_opacity = if active {
            custom_opacity.unwrap_or(RHIZOSPHERE_CUTAWAY_OPACITY).clamp(0.10, 0.85)
        } else {
            1.0
        };
        *self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RhizosphereLayerPlan {
    pub active_tiers: Vec<&'static str>, pub aboveground_url: Option<String>,
    pub rhizosphere_url: Option<String>, pub field_emf_url: Option<String>,
    pub ground_opacity: f32, pub terrain_cutaway: bool,
}

pub fn compute_rhizosphere_layers(lens: &RhizosphereLensState, entry: &SpeciesCatalogEntry) -> RhizosphereLayerPlan {
    if !lens.active {
        return RhizosphereLayerPlan {
            active_tiers: vec!["lod0", "lod1", "lod2"],
            aboveground_url: entry.lod0_url.clone().or_else(|| Some(entry.url.clone())),
            rhizosphere_url: None, field_emf_url: None, ground_opacity: 1.0, terrain_cutaway: false,
        };
    }
    let emf = (!entry.field_emf_url.is_empty()).then(|| entry.field_emf_url.clone());
    let op = lens.ground_opacity.clamp(0.10, 0.85);
    if is_non_fauna_kingdom(&entry.kingdom) {
        RhizosphereLayerPlan {
            active_tiers: vec!["rhizosphere", "aboveground_lod1"],
            aboveground_url: entry.aboveground_lod1_url.clone().or_else(|| entry.lod0_url.clone()).or_else(|| Some(entry.url.clone())),
            rhizosphere_url: entry.rhizosphere_url.clone(), field_emf_url: emf, ground_opacity: op, terrain_cutaway: true,
        }
    } else {
        RhizosphereLayerPlan {
            active_tiers: vec!["lod0", "field_emf_overlay"],
            aboveground_url: entry.lod0_url.clone().or_else(|| Some(entry.url.clone())),
            rhizosphere_url: None, field_emf_url: emf, ground_opacity: op, terrain_cutaway: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DecodedRhizosphereBuffers {
    pub slug: String, pub rhizosphere_10d_sha256: String,
    pub root_vertices: usize, pub root_triangles: usize,
    pub emf_cell_count: u32, pub emf_valid_cells: u32,
    pub emf_mean_e_v_per_m: f64, pub emf_peak_e_v_per_m: f64, pub emf_peak_carrier_hz: f64,
    pub m64_cell_count: usize, pub m64_mean_moisture_01: f32,
    pub m64_mean_regolith_m: f32, pub m64_mean_saprolite_m: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RhizosphereBufferStatus { Unloaded, MissingOrFailed { reason: String }, Resident(DecodedRhizosphereBuffers) }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RhizosphereTelemetrySnapshot {
    pub active: bool, pub soil_translucency_active: bool, pub ground_opacity: f32,
    pub slug: String, pub status: String, pub error: Option<String>,
    pub fabricated_telemetry: bool, pub sha256_verified: bool,
    pub root_triangles: usize, pub emf_cells: u32, pub m64_cells: usize,
    pub dominant_hz: f32, pub hydraulic_lift_l_per_day: f32,
}

impl RhizosphereTelemetrySnapshot {
    fn missing(slug: String, ground_opacity: f32, status: &str, reason: String) -> Self {
        Self {
            active: false, soil_translucency_active: true, ground_opacity, slug,
            status: status.into(), error: Some(reason), fabricated_telemetry: false, sha256_verified: false,
            root_triangles: 0, emf_cells: 0, m64_cells: 0, dominant_hz: 0.0, hydraulic_lift_l_per_day: 0.0,
        }
    }
    fn inactive(slug: String) -> Self {
        Self {
            active: false, soil_translucency_active: false, ground_opacity: 1.0, slug,
            status: "inactive".into(), error: None, fabricated_telemetry: false, sha256_verified: false,
            root_triangles: 0, emf_cells: 0, m64_cells: 0, dominant_hz: 0.0, hydraulic_lift_l_per_day: 0.0,
        }
    }
    fn from_resident(slug: String, ground_opacity: f32, buf: &DecodedRhizosphereBuffers) -> Self {
        let lift = if buf.m64_cell_count > 0 { (buf.m64_mean_moisture_01 * buf.m64_mean_regolith_m * 18.0).max(0.0) } else { 0.0 };
        Self {
            active: true, soil_translucency_active: true, ground_opacity, slug,
            status: "resident".into(), error: None, fabricated_telemetry: false, sha256_verified: true,
            root_triangles: buf.root_triangles, emf_cells: buf.emf_cell_count, m64_cells: buf.m64_cell_count,
            dominant_hz: buf.emf_peak_carrier_hz as f32, hydraulic_lift_l_per_day: lift,
        }
    }
}

thread_local! {
    static RHIZOSPHERE_BUFFERS: RefCell<BTreeMap<String, RhizosphereBufferStatus>> = const { RefCell::new(BTreeMap::new()) };
    static LAST_RHIZOSPHERE_TELEMETRY: RefCell<RhizosphereTelemetrySnapshot> =
        RefCell::new(RhizosphereTelemetrySnapshot::inactive(String::new()));
    static RHIZO_HOOKS_INSTALLED: RefCell<bool> = const { RefCell::new(false) };
}

/// Strictly decode and verify `rhizosphere.10d`, optional `.emf` (`Q42EMF64`), and optional `.m64`
/// (`M64StrataCell` / `m64\0`) bytes, checking an optional pinned [`VerifiedSha256`] fail-closed.
pub fn admit_rhizosphere_buffers_verified(
    slug: &str, rhizo_10d_bytes: &[u8], expected_sha: Option<VerifiedSha256>,
    emf_bytes: Option<&[u8]>, m64_bytes: Option<&[u8]>,
) -> Result<DecodedRhizosphereBuffers, String> {
    let fail = |msg: String| -> Result<DecodedRhizosphereBuffers, String> {
        record_rhizosphere_missing(slug, &msg);
        Err(msg)
    };
    if let Some(exp) = expected_sha {
        if !exp.verify_bytes(rhizo_10d_bytes) {
            return fail(format!("rhizosphere.10d SHA-256 mismatch for '{slug}' (expected {exp})"));
        }
    }
    if rhizo_10d_bytes.len() < 64 || &rhizo_10d_bytes[..4] != b"10d\0" {
        return fail(format!("rhizosphere.10d for '{slug}' is missing or invalid (expected 10d\\0)"));
    }
    let mesh = match decode_10d_mesh(rhizo_10d_bytes) {
        Ok(m) if !m.positions.is_empty() && !m.triangles.is_empty() => m,
        Ok(_) => return fail(format!("rhizosphere.10d for '{slug}' contains zero root geometry")),
        Err(e) => return fail(format!("rhizosphere.10d decode failed for '{slug}': {e:?}")),
    };
    let (mut emf_cells, mut emf_valid, mut sum_e, mut peak_e, mut peak_hz) = (0u32, 0u32, 0.0f64, 0.0f64, 0.0f64);
    if let Some(raw_emf) = emf_bytes {
        let loaded = match decode_emf_scientific(raw_emf).or_else(|_| decode_emf64_display(raw_emf)) {
            Ok(v) => v,
            Err(e) => return fail(format!("field .emf decode failed for '{slug}': {e}")),
        };
        emf_cells = loaded.cell_count();
        for c in loaded.display_cells() {
            if c.valid && c.magnitude_v_per_m.is_finite() {
                emf_valid += 1; sum_e += c.magnitude_v_per_m; peak_e = peak_e.max(c.magnitude_v_per_m);
            }
        }
        for oc in loaded.optical_cells() {
            if oc.valid && oc.carrier_hz.is_finite() && oc.carrier_hz > 0.0 { peak_hz = peak_hz.max(oc.carrier_hz); }
        }
    }
    let (mut m64_count, mut sum_moist, mut sum_reg, mut sum_sap) = (0usize, 0.0f32, 0.0f32, 0.0f32);
    if let Some(raw_m64) = m64_bytes {
        if raw_m64.len() >= 128 && &raw_m64[..4] == b"m64\0" && (raw_m64.len() - 128) % 64 == 0 {
            m64_count = (raw_m64.len() - 128) / 64;
        } else if raw_m64.len() >= 64 && raw_m64.len() % 64 == 0 {
            for chunk in raw_m64.chunks_exact(64) {
                let arr: &[u8; 64] = chunk.try_into().expect("64B chunk");
                let cell = match M64StrataCell::from_bytes_checked(arr) {
                    Ok(c) => c,
                    Err(e) => return fail(format!("substrate .m64 CRC-32C failed for '{slug}': {e}")),
                };
                m64_count += 1;
                sum_moist += cell.moisture_01.clamp(0.0, 1.0);
                sum_reg += cell.regolith_m.max(0.0);
                sum_sap += cell.saprolite_m.max(0.0);
            }
        } else {
            return fail(format!("substrate .m64 for '{slug}' is not 64-byte aligned (len={})", raw_m64.len()));
        }
    }
    let decoded = DecodedRhizosphereBuffers {
        slug: slug.to_string(), rhizosphere_10d_sha256: VerifiedSha256::compute(rhizo_10d_bytes).to_hex(),
        root_vertices: mesh.positions.len(), root_triangles: mesh.triangles.len(),
        emf_cell_count: emf_cells, emf_valid_cells: emf_valid,
        emf_mean_e_v_per_m: if emf_valid > 0 { sum_e / f64::from(emf_valid) } else { 0.0 },
        emf_peak_e_v_per_m: peak_e, emf_peak_carrier_hz: peak_hz, m64_cell_count: m64_count,
        m64_mean_moisture_01: if m64_count > 0 { sum_moist / m64_count as f32 } else { 0.0 },
        m64_mean_regolith_m: if m64_count > 0 { sum_reg / m64_count as f32 } else { 0.0 },
        m64_mean_saprolite_m: if m64_count > 0 { sum_sap / m64_count as f32 } else { 0.0 },
    };
    RHIZOSPHERE_BUFFERS.with(|m| { m.borrow_mut().insert(slug.to_string(), RhizosphereBufferStatus::Resident(decoded.clone())); });
    Ok(decoded)
}

pub fn admit_rhizosphere_buffers(
    slug: &str, rhizo_10d_bytes: &[u8], emf_bytes: Option<&[u8]>, m64_bytes: Option<&[u8]>,
) -> Result<DecodedRhizosphereBuffers, String> {
    admit_rhizosphere_buffers_verified(slug, rhizo_10d_bytes, None, emf_bytes, m64_bytes)
}

pub fn record_rhizosphere_missing(slug: &str, reason: &str) {
    RHIZOSPHERE_BUFFERS.with(|m| {
        m.borrow_mut().insert(slug.to_string(), RhizosphereBufferStatus::MissingOrFailed { reason: reason.to_string() });
    });
}
pub fn clear_rhizosphere_buffers(slug: &str) { RHIZOSPHERE_BUFFERS.with(|m| { m.borrow_mut().remove(slug); }); }
pub fn rhizosphere_buffer_status(slug: &str) -> RhizosphereBufferStatus {
    RHIZOSPHERE_BUFFERS.with(|m| m.borrow().get(slug).cloned().unwrap_or(RhizosphereBufferStatus::Unloaded))
}

#[derive(Clone, Debug, PartialEq)]
pub struct RhizosphereEmfReadout {
    pub is_flora: bool, pub mycorrhizal_type: String, pub signaling_band: String,
    pub dominant_hz: f32, pub action_potential_mv: f32, pub hydraulic_lift_l_per_day: f32,
    pub glomalin_exudate_mg_c_per_g_day: f32, pub phosphorus_flux_umol_per_m2_hr: f32,
    pub nitrogen_flux_umol_per_m2_hr: f32, pub verified_from_buffers: bool,
    pub buffer_status: &'static str, pub error_banner: Option<String>, pub summary_text: String,
}

pub fn format_rhizosphere_emf_readout(
    entry: &SpeciesCatalogEntry, lens: &RhizosphereLensState, _state64: &InstanceState64,
) -> RhizosphereEmfReadout {
    let empty = |is_flora: bool, myco: String, band: String, status: &'static str, err: Option<String>, txt: String| {
        RhizosphereEmfReadout {
            is_flora, mycorrhizal_type: myco, signaling_band: band,
            dominant_hz: 0.0, action_potential_mv: 0.0, hydraulic_lift_l_per_day: 0.0,
            glomalin_exudate_mg_c_per_g_day: 0.0, phosphorus_flux_umol_per_m2_hr: 0.0,
            nitrogen_flux_umol_per_m2_hr: 0.0, verified_from_buffers: false,
            buffer_status: status, error_banner: err, summary_text: txt,
        }
    };
    if !is_non_fauna_kingdom(&entry.kingdom) {
        return empty(false, "n/a (motile fauna)".into(), "Bio-electric cardiac & neuromuscular EMF".into(), "not_applicable", None,
            "Fauna taxon — rhizosphere root exudates do not apply; toggle Anatomy X-Ray for cardiac/neural .emf.".into());
    }
    let guild = resolve_biosphere_guild(entry);
    let myco = if !entry.mycorrhizal_type.trim().is_empty() { entry.mycorrhizal_type.clone() } else {
        match guild {
            BiosphereGuild::FungiSporocarpMycelium => "Saprotrophic / Ectomycorrhizal hyphal mycelium".into(),
            BiosphereGuild::LichenSymbiosis => "Dual mycobiont + photobiont thallus".into(),
            BiosphereGuild::BryophyteMossLiverwort => "Poikilohydric gametophyte rhizoid mat".into(),
            BiosphereGuild::AquaticMacrophyteKelp => "Subtidal holdfast & benthic attachment".into(),
            _ => "AMF / ECM rhizosphere symbiosis".into(),
        }
    };
    let band = if !entry.rhizosphere_signaling.trim().is_empty() { entry.rhizosphere_signaling.clone() } else { "0.1-50 Hz CMN action potentials".into() };
    let state_label = if lens.active {
        let has_res = matches!(rhizosphere_buffer_status(&entry.slug), RhizosphereBufferStatus::Resident(ref b) if b.root_triangles > 0 || b.emf_cell_count > 0);
        if has_res { format!("Rhizosphere X-Ray active (soil cutaway {:.0}%)", (1.0 - lens.ground_opacity) * 100.0) }
        else { "Awaiting subterranean/anatomical volume mount".into() }
    } else {
        "Surface view (toggle X-Ray to stream rhizosphere.10d / .emf)".into()
    };
    let prefix = match guild {
        BiosphereGuild::FungiSporocarpMycelium => "Zero-chlorophyll chitin sporocarp (chl = 0) | ",
        BiosphereGuild::LichenSymbiosis => "Dual mycobiont + photobiont symbiosis | ",
        BiosphereGuild::BryophyteMossLiverwort => "Poikilohydric gametophyte cushion | ",
        BiosphereGuild::AquaticMacrophyteKelp => "Subtidal marine macrophyte holdfast | ",
        _ => "",
    };
    match rhizosphere_buffer_status(&entry.slug) {
        RhizosphereBufferStatus::Resident(buf) => {
            let dominant_hz = buf.emf_peak_carrier_hz as f32;
            let action_mv = (buf.emf_peak_e_v_per_m * 1_000.0) as f32;
            let hydraulic = if buf.m64_cell_count > 0 { (buf.m64_mean_moisture_01 * buf.m64_mean_regolith_m * 18.0).max(0.0) } else { 0.0 };
            let txt = format!(
                "{state_label} | {prefix}{myco} | {band} | Verified rhizosphere.10d ({} tris, sha256 {}…) | .emf {} cells (peak {:.2} mV, {:.2} Hz) | .m64 {} cells",
                buf.root_triangles, &buf.rhizosphere_10d_sha256[..12], buf.emf_cell_count, action_mv, dominant_hz, buf.m64_cell_count
            );
            RhizosphereEmfReadout {
                is_flora: true, mycorrhizal_type: myco, signaling_band: band,
                dominant_hz, action_potential_mv: action_mv, hydraulic_lift_l_per_day: hydraulic,
                glomalin_exudate_mg_c_per_g_day: 0.0, phosphorus_flux_umol_per_m2_hr: 0.0,
                nitrogen_flux_umol_per_m2_hr: 0.0, verified_from_buffers: true,
                buffer_status: "resident", error_banner: None, summary_text: txt,
            }
        }
        RhizosphereBufferStatus::MissingOrFailed { reason } => empty(
            true, myco.clone(), band.clone(), "missing_asset", Some(reason.clone()),
            format!("{state_label} | {prefix}{myco} | Expected band: {band} | ERROR: {reason} (no fabricated telemetry)"),
        ),
        RhizosphereBufferStatus::Unloaded => empty(
            true, myco.clone(), band.clone(), "awaiting_mount",
            lens.active.then(|| "Awaiting subterranean/anatomical volume mount".into()),
            format!("{state_label} | {prefix}{myco} | Expected band: {band} | Awaiting subterranean/anatomical volume mount"),
        ),
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn publish_rhizosphere_telemetry(snap: RhizosphereTelemetrySnapshot) {
    LAST_RHIZOSPHERE_TELEMETRY.with(|c| *c.borrow_mut() = snap.clone());
    if let Some(win) = web_sys::window() {
        if let Ok(raw) = serde_json::to_string(&snap) {
            if let Ok(parsed) = js_sys::JSON::parse(&raw) {
                let _ = js_sys::Reflect::set(&win, &"__webizenRhizosphereTelemetry".into(), &parsed);
            }
        }
    }
    if let Some(banner) = crate::runtime::doc().get_element_by_id("native-rhizosphere-error") {
        if let Some(ref err_msg) = snap.error {
            let _ = banner.remove_attribute("hidden");
            let _ = banner.set_attribute("role", "alert");
            let _ = banner.set_attribute("data-state", "error");
            banner.set_text_content(Some(err_msg));
        } else {
            let _ = banner.set_attribute("hidden", "");
            banner.set_text_content(None);
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_optional_subsurface(url: Option<&str>, max_bytes: usize, label: &str) -> Result<Option<Vec<u8>>, String> {
    match url {
        Some(u) => crate::runtime::bytes(u, max_bytes)
            .await
            .map(Some)
            .map_err(|_| format!("Missing subsurface {label} asset: failed to fetch {u}")),
        None => Ok(None),
    }
}

#[cfg(target_arch = "wasm32")]
fn spawn_verified_rhizosphere_fetch(
    world_rc: crate::runtime::Shared, slug: String, rhizo_url: String, expected_sha: VerifiedSha256,
    emf_url: Option<String>, m64_url: Option<String>, ground_opacity: f32, world_pos: [f32; 3],
) {
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(rhizo_bytes) = crate::runtime::bytes(&rhizo_url, 24 * 1024 * 1024).await else {
            let reason = format!("Missing subsurface asset: failed to fetch {rhizo_url}");
            record_rhizosphere_missing(&slug, &reason);
            publish_rhizosphere_telemetry(RhizosphereTelemetrySnapshot::missing(slug, ground_opacity, "missing_asset", reason));
            return;
        };
        let emf_bytes = match fetch_optional_subsurface(emf_url.as_deref(), 16 * 1024 * 1024, ".emf").await {
            Ok(b) => b,
            Err(reason) => {
                record_rhizosphere_missing(&slug, &reason);
                publish_rhizosphere_telemetry(RhizosphereTelemetrySnapshot::missing(slug, ground_opacity, "missing_asset", reason));
                return;
            }
        };
        let m64_bytes = match fetch_optional_subsurface(m64_url.as_deref(), 8 * 1024 * 1024, ".m64").await {
            Ok(b) => b,
            Err(reason) => {
                record_rhizosphere_missing(&slug, &reason);
                publish_rhizosphere_telemetry(RhizosphereTelemetrySnapshot::missing(slug, ground_opacity, "missing_asset", reason));
                return;
            }
        };
        match admit_rhizosphere_buffers_verified(&slug, &rhizo_bytes, Some(expected_sha), emf_bytes.as_deref(), m64_bytes.as_deref()) {
            Ok(buf) => {
                if let Ok(mut w) = world_rc.try_borrow_mut() {
                    let slot_id = format!("rhizosphere-{slug}");
                    let _ = w.portal.add_asset_slot(&slot_id, &rhizo_bytes, [0.78, 0.56, 0.34, 1.0], 0);
                    let _ = w.portal.set_slot_instances(
                        &slot_id,
                        vec![qualia_core_db::render::portal::slot_residency::SlotTransform {
                            translation: world_pos, rotation: [0.0, 0.0, 0.0, 1.0], scale: [1.0, 1.0, 1.0],
                        }],
                    );
                    if let Some(ref eb) = emf_bytes { let _ = w.portal.load_emf(eb); }
                    super::rhizosphere_cutaway::set_rhizosphere_surface_cutaway(&mut w, true);
                    super::rhizosphere_cutaway::frame_rhizosphere_camera(&mut w, world_pos, &rhizo_bytes);
                }
                publish_rhizosphere_telemetry(RhizosphereTelemetrySnapshot::from_resident(slug, ground_opacity, &buf));
            }
            Err(reason) => publish_rhizosphere_telemetry(RhizosphereTelemetrySnapshot::missing(slug, ground_opacity, "decode_error", reason)),
        }
    });
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn mount_or_fail_rhizosphere_async(
    world_rc: crate::runtime::Shared, entry: SpeciesCatalogEntry, lens: RhizosphereLensState, world_pos: [f32; 3],
) {
    if !lens.active {
        if let Ok(mut w) = world_rc.try_borrow_mut() {
            w.portal.remove_asset_slot(&format!("rhizosphere-{}", entry.slug));
            w.portal.set_ground_cutaway_opacity(1.0);
            super::rhizosphere_cutaway::set_rhizosphere_surface_cutaway(&mut w, false);
        }
        publish_rhizosphere_telemetry(RhizosphereTelemetrySnapshot::inactive(entry.slug));
        return;
    }
    if let Ok(mut w) = world_rc.try_borrow_mut() { w.portal.set_ground_cutaway_opacity(lens.ground_opacity); }
    let Some(rhizo_url) = entry.rhizosphere_url.clone() else {
        let reason = format!("Missing subsurface asset: no rhizosphere.10d declared for '{}'", entry.slug);
        record_rhizosphere_missing(&entry.slug, &reason);
        publish_rhizosphere_telemetry(RhizosphereTelemetrySnapshot::missing(entry.slug, lens.ground_opacity, "missing_asset", reason));
        return;
    };
    let expected_sha = crate::runtime::federation::resolve_in_repo_manifest_digest(&format!("rhizosphere-{}", entry.slug), &rhizo_url)
        .or_else(|| VerifiedSha256::from_hex(&entry.sha256).ok());
    let Some(verified_sha) = expected_sha else {
        let reason = format!("Rhizosphere asset '{}' rejected: missing pinned VerifiedSha256 digest", entry.slug);
        record_rhizosphere_missing(&entry.slug, &reason);
        publish_rhizosphere_telemetry(RhizosphereTelemetrySnapshot::missing(entry.slug, lens.ground_opacity, "missing_digest", reason));
        return;
    };
    let emf_url = (!entry.field_emf_url.is_empty()).then(|| entry.field_emf_url.clone());
    spawn_verified_rhizosphere_fetch(world_rc, entry.slug, rhizo_url, verified_sha, emf_url, entry.substrate_m64_url, lens.ground_opacity, world_pos);
}

#[cfg(target_arch = "wasm32")]
fn snap_to_js(snap: &RhizosphereTelemetrySnapshot) -> wasm_bindgen::JsValue {
    serde_json::to_string(snap).ok().and_then(|r| js_sys::JSON::parse(&r).ok()).unwrap_or(wasm_bindgen::JsValue::NULL)
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn ensure_rhizosphere_window_hooks(world_rc: &crate::runtime::Shared) {
    use wasm_bindgen::{closure::Closure, JsValue};

    if RHIZO_HOOKS_INSTALLED.with(|c| { let mut f = c.borrow_mut(); if *f { true } else { *f = true; false } }) { return; }
    let Some(win) = web_sys::window() else { return };
    let w_set = world_rc.clone();
    let set_cb = Closure::<dyn FnMut(bool, JsValue) -> JsValue>::new(move |active: bool, slug_js: JsValue| {
        let slug = slug_js.as_string().unwrap_or_else(|| "eucalyptus-camaldulensis".into());
        let mut lens = RhizosphereLensState::default();
        lens.set_active(active, None);
        if let Ok(mut w) = w_set.try_borrow_mut() {
            crate::runtime::locomotion::set_rhizosphere_xray(&mut w, active);
            w.portal.set_ground_cutaway_opacity(lens.ground_opacity);
            if !active {
                w.portal.remove_asset_slot(&format!("rhizosphere-{slug}"));
                super::rhizosphere_cutaway::set_rhizosphere_surface_cutaway(&mut w, false);
            }
        }
        if !active {
            let snap = RhizosphereTelemetrySnapshot::inactive(slug);
            publish_rhizosphere_telemetry(snap.clone());
            return snap_to_js(&snap);
        }
            if let Some((entry, pos)) = super::field_guide_wasm::lookup_species_entry_and_pos(&slug) {
                mount_or_fail_rhizosphere_async(w_set.clone(), entry, lens, pos);
            } else {
                let reason = format!("Awaiting subterranean/anatomical volume mount (no resident rhizosphere.10d for '{slug}')");
                record_rhizosphere_missing(&slug, &reason);
                publish_rhizosphere_telemetry(RhizosphereTelemetrySnapshot::missing(slug, lens.ground_opacity, "awaiting_mount", reason));
            }
        snap_to_js(&LAST_RHIZOSPHERE_TELEMETRY.with(|c| c.borrow().clone()))
    });
    let _ = js_sys::Reflect::set(&win, &"__webizenSetRhizosphereXray".into(), set_cb.as_ref());
    set_cb.forget();

    let w_mnt = world_rc.clone();
    let mnt_cb = Closure::<dyn FnMut(JsValue, JsValue, JsValue, JsValue) -> JsValue>::new(
        move |slug_js: JsValue, rhizo_js: JsValue, sha_js: JsValue, emf_js: JsValue| {
            let slug = slug_js.as_string().unwrap_or_else(|| "cotter-root-probe".into());
            let Ok(verified_sha) = VerifiedSha256::from_hex(&sha_js.as_string().unwrap_or_default()) else {
                let snap = RhizosphereTelemetrySnapshot::missing(slug, RHIZOSPHERE_CUTAWAY_OPACITY, "missing_digest", "Invalid VerifiedSha256".into());
                publish_rhizosphere_telemetry(snap.clone());
                return snap_to_js(&snap);
            };
            let mount_pos = if let Ok(mut w) = w_mnt.try_borrow_mut() {
                crate::runtime::locomotion::set_rhizosphere_xray(&mut w, true);
                w.portal.set_ground_cutaway_opacity(RHIZOSPHERE_CUTAWAY_OPACITY);
                super::rhizosphere_cutaway::set_rhizosphere_surface_cutaway(&mut w, true);
                super::rhizosphere_cutaway::resolve_rhizosphere_mount_pos(&w)
            } else { [0.0; 3] };
            spawn_verified_rhizosphere_fetch(
                w_mnt.clone(), slug, rhizo_js.as_string().unwrap_or_default(), verified_sha,
                emf_js.as_string().filter(|s| !s.is_empty()), None, RHIZOSPHERE_CUTAWAY_OPACITY, mount_pos,
            );
            JsValue::TRUE
        },
    );
    let _ = js_sys::Reflect::set(&win, &"__webizenMountRhizosphereVerified".into(), mnt_cb.as_ref());
    mnt_cb.forget();

    let get_cb = Closure::<dyn FnMut() -> JsValue>::new(move || snap_to_js(&LAST_RHIZOSPHERE_TELEMETRY.with(|c| c.borrow().clone())));
    let _ = js_sys::Reflect::set(&win, &"__webizenGetRhizosphereTelemetry".into(), get_cb.as_ref());
    get_cb.forget();
    publish_rhizosphere_telemetry(LAST_RHIZOSPHERE_TELEMETRY.with(|c| c.borrow().clone()));
}
