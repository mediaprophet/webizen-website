//! Sun -> L1 -> Magnetosphere -> Ionosphere -> GAEC -> Canberra Space Weather HUD & Aurora Australis (WP-4).
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! Licensed under Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).
//!
//! Hydrates Cycle 25 telemetry from `/data/ewm/space-camp/space-weather-coupling.q42`,
//! verifies `/intenteco/celestial-sun-activity/dist/variants/heliosphere-coupling.emf` (`Q42EMF64` v4 header),
//! provides interactive Quiet Solar Wind vs G5 Cycle 25 Storm comparison state,
//! and drives the non-blocking CSS/SVG Aurora Australis curtain (`#webizen-aurora-australis`).

#![allow(dead_code)]

use std::cell::{Cell, RefCell};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use web_sys::Element;

/// Sealed Q42VOL v4 volume encoding the 5-stage Sun-to-Canberra space-weather circuit.
pub const VOLUME_URL: &str = "/data/ewm/space-camp/space-weather-coupling.q42";
/// Sealed Q42EMF64 v4 Hilbert-brick field container for heliosphere-to-ground coupling.
pub const EMF_URL: &str = "/intenteco/celestial-sun-activity/dist/variants/heliosphere-coupling.emf";
/// Magic identifier for `.emf` containers.
pub const EMF_MAGIC: &[u8; 8] = b"Q42EMF64";

pub const SWX_NS: &str = "https://ns.webcivics.net/spaceweather#";
pub const ROOT_URI: &str = "https://webizen.au/space-camp/space-weather-coupling";
pub const STAGE1_URI: &str = "https://ns.webcivics.net/spaceweather#Stage1_SolarDynamoParkerSpiral";
pub const STAGE2_URI: &str = "https://ns.webcivics.net/spaceweather#Stage2_L1DaysideReconnection";
pub const STAGE3_URI: &str = "https://ns.webcivics.net/spaceweather#Stage3_BirkelandThermosphereTec";
pub const STAGE4_URI: &str = "https://ns.webcivics.net/spaceweather#Stage4_GaecCloudMicrophysics";
pub const STAGE5_URI: &str = "https://ns.webcivics.net/spaceweather#Stage5_CanberraBomGroundInduction";

pub const AURORA_VEIL_ID: &str = "webizen-aurora-australis";
pub const EVENT_SPACE_WEATHER_TOGGLE: &str = "webizen:space-weather-toggle";
pub const EVENT_STAR_CHART_TOGGLE: &str = "webizen:star-chart-toggle";

/// Interactive space-weather comparison regime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpaceWeatherMode {
    QuietSolarWind,
    Cycle25BenchmarkStorm,
}

impl SpaceWeatherMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::QuietSolarWind => "QuietSolarWind",
            Self::Cycle25BenchmarkStorm => "Cycle25BenchmarkStorm",
        }
    }

    pub const fn toggle(self) -> Self {
        match self {
            Self::QuietSolarWind => Self::Cycle25BenchmarkStorm,
            Self::Cycle25BenchmarkStorm => Self::QuietSolarWind,
        }
    }

    pub const fn badge_label(self) -> &'static str {
        match self {
            Self::QuietSolarWind => "Quiet Kp 2.3 · Bz +2.1 nT · 385 km/s",
            Self::Cycle25BenchmarkStorm => {
                "G5 Storm Kp 9.0 · Bz -14.8 nT · 680 km/s · Aurora Australis Active"
            }
        }
    }
}

/// First-64-byte structural summary of a `Q42EMF64` v4 container header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmfHeaderSummary {
    pub version: u16,
    pub header_bytes: u16,
    pub flags: u32,
    pub file_bytes: u64,
    pub directory_offset: u64,
    pub brick_count: u32,
    pub metadata_offset: u64,
    pub metadata_len: u64,
}

/// Verify the leading 64 bytes of a `Q42EMF64` container (for HTTP Range prefix checks).
pub fn verify_emf_header(bytes: &[u8]) -> Option<EmfHeaderSummary> {
    if bytes.len() < 64 || &bytes[..8] != EMF_MAGIC {
        return None;
    }
    let version = u16::from_le_bytes([bytes[8], bytes[9]]);
    let header_bytes = u16::from_le_bytes([bytes[10], bytes[11]]);
    let flags = u32::from_le_bytes(bytes[12..16].try_into().ok()?);
    let file_bytes = u64::from_le_bytes(bytes[16..24].try_into().ok()?);
    let directory_offset = u64::from_le_bytes(bytes[24..32].try_into().ok()?);
    let brick_count = u32::from_le_bytes(bytes[32..36].try_into().ok()?);
    let directory_entry_bytes = u16::from_le_bytes([bytes[36], bytes[37]]);
    let directory_schema_version = u16::from_le_bytes([bytes[38], bytes[39]]);
    let metadata_offset = u64::from_le_bytes(bytes[40..48].try_into().ok()?);
    let metadata_len = u64::from_le_bytes(bytes[48..56].try_into().ok()?);

    if version != 4
        || header_bytes != 128
        || (flags & !1) != 0
        || file_bytes < 128
        || directory_offset != 128
        || brick_count == 0
        || directory_entry_bytes != 128
        || directory_schema_version != 1
    {
        return None;
    }

    let expected_meta_start = 128u64.checked_add(u64::from(brick_count).checked_mul(128)?)?;
    if metadata_offset != expected_meta_start
        || metadata_offset.checked_add(metadata_len)? > file_bytes
    {
        return None;
    }

    Some(EmfHeaderSummary {
        version,
        header_bytes,
        flags,
        file_bytes,
        directory_offset,
        brick_count,
        metadata_offset,
        metadata_len,
    })
}

/// Coupled Sun -> L1 -> Magnetosphere -> Ionosphere -> GAEC -> Canberra physical telemetry.
#[derive(Clone, Debug, PartialEq)]
pub struct SpaceWeatherSnapshot {
    pub mode: SpaceWeatherMode,
    pub solar_cycle: u32,
    pub sunspot_number: f64,
    pub f107_sfu: f64,
    pub solar_wind_km_s: f64,
    pub proton_density_cm3: f64,
    pub dynamic_pressure_npa: f64,
    pub imf_bz_nt: f64,
    pub magnetopause_re: f64,
    pub bow_shock_re: f64,
    pub dst_nt: f64,
    pub kp_index: f64,
    pub noaa_g_scale: u8,
    pub birkeland_moment_am: f64,
    pub tec_tecu: f64,
    pub auroral_oval_lat_deg: f64,
    pub gaec_ez_vm: f64,
    pub gaec_jz_pa_m2: f64,
    pub forbush_decrease_pct: f64,
    pub regional_k_index: u8,
    pub ground_db_dt_nt_s: f64,
    pub telluric_e_vm: f64,
    pub hydrated_from_q42: bool,
    pub emf_verified: bool,
}

impl Default for SpaceWeatherSnapshot {
    fn default() -> Self {
        Self::cycle25_benchmark_default()
    }
}

impl SpaceWeatherSnapshot {
    /// Default Cycle 25 benchmark storm snapshot prior to async Q42 hydration.
    pub fn cycle25_benchmark_default() -> Self {
        Self {
            mode: SpaceWeatherMode::Cycle25BenchmarkStorm,
            solar_cycle: 25,
            sunspot_number: 94.484_199_523_925_78,
            f107_sfu: 143.587_371_826_171_88,
            solar_wind_km_s: 680.0,
            proton_density_cm3: 14.0,
            dynamic_pressure_npa: 10.8318,
            imf_bz_nt: -14.8,
            magnetopause_re: 6.3738,
            bow_shock_re: 9.6634,
            dst_nt: -298.4,
            kp_index: 9.0,
            noaa_g_scale: 5,
            birkeland_moment_am: 1_400_000.0,
            tec_tecu: 38.49,
            auroral_oval_lat_deg: 47.6,
            gaec_ez_vm: -130.0,
            gaec_jz_pa_m2: 2.4,
            forbush_decrease_pct: 4.8,
            regional_k_index: 6,
            ground_db_dt_nt_s: 42.5,
            telluric_e_vm: 1.85,
            hydrated_from_q42: false,
            emf_verified: false,
        }
    }

    /// Quiet solar wind baseline for interactive storm vs quiet comparison.
    pub fn quiet_solar_wind() -> Self {
        Self {
            mode: SpaceWeatherMode::QuietSolarWind,
            solar_cycle: 25,
            sunspot_number: 94.484_199_523_925_78,
            f107_sfu: 143.587_371_826_171_88,
            solar_wind_km_s: 385.0,
            proton_density_cm3: 4.2,
            dynamic_pressure_npa: 1.04,
            imf_bz_nt: 2.1,
            magnetopause_re: 11.24,
            bow_shock_re: 16.09,
            dst_nt: 4.0,
            kp_index: 2.3,
            noaa_g_scale: 0,
            birkeland_moment_am: 180_000.0,
            tec_tecu: 18.2,
            auroral_oval_lat_deg: 61.7,
            gaec_ez_vm: -115.0,
            gaec_jz_pa_m2: 1.9,
            forbush_decrease_pct: 0.0,
            regional_k_index: 2,
            ground_db_dt_nt_s: 1.4,
            telluric_e_vm: 0.06,
            hydrated_from_q42: false,
            emf_verified: false,
        }
    }

    /// Hydrate Cycle 25 parameters from admitted `space-weather-coupling.q42` triples.
    pub fn from_quin_index(idx: &super::super::knowledge::QuinIndex) -> Self {
        let mut snap = Self::cycle25_benchmark_default();
        let mut hits = 0usize;

        if let Some(v) = q42_u32(idx, ROOT_URI, "solarCycle")
            .or_else(|| q42_u32(idx, STAGE1_URI, "solarCycle"))
        {
            snap.solar_cycle = v;
            hits += 1;
        }
        if let Some(v) = q42_f64(idx, ROOT_URI, "sunspotNumber")
            .or_else(|| q42_f64(idx, STAGE1_URI, "sunspotNumber"))
        {
            snap.sunspot_number = v;
            hits += 1;
        }
        if let Some(v) = q42_f64(idx, ROOT_URI, "f107RadioFluxSfu")
            .or_else(|| q42_f64(idx, STAGE1_URI, "f107RadioFluxSfu"))
        {
            snap.f107_sfu = v;
            hits += 1;
        }
        if let Some(v) = q42_f64(idx, STAGE2_URI, "solarWindSpeedKmS") {
            snap.solar_wind_km_s = v;
            hits += 1;
        }
        if let Some(v) = q42_f64(idx, STAGE2_URI, "protonDensityCm3") {
            snap.proton_density_cm3 = v;
            hits += 1;
        }
        if let Some(v) = q42_f64(idx, STAGE2_URI, "dynamicPressureNpa") {
            snap.dynamic_pressure_npa = v;
        }
        if let Some(v) = q42_f64(idx, STAGE2_URI, "imfBzGSM") {
            snap.imf_bz_nt = v;
            hits += 1;
        }
        if let Some(v) = q42_f64(idx, STAGE2_URI, "magnetopauseStandoffRe") {
            snap.magnetopause_re = v;
            hits += 1;
        }
        if let Some(v) = q42_f64(idx, STAGE2_URI, "bowShockRe") {
            snap.bow_shock_re = v;
        }
        if let Some(v) = q42_f64(idx, STAGE2_URI, "dstIndexNt") {
            snap.dst_nt = v;
            hits += 1;
        }
        if let Some(v) = q42_f64(idx, STAGE2_URI, "kpIndex") {
            snap.kp_index = v;
            hits += 1;
        }
        if let Some(v) = q42_u8(idx, STAGE2_URI, "noaaGScale") {
            snap.noaa_g_scale = v;
        }
        if let Some(v) = q42_f64(idx, STAGE3_URI, "birkelandCurrentMomentAm") {
            snap.birkeland_moment_am = v;
        }
        if let Some(v) = q42_f64(idx, STAGE3_URI, "tecTecu") {
            snap.tec_tecu = v;
        }
        if let Some(v) = q42_f64(idx, STAGE3_URI, "auroralOvalEquatorwardLatDeg") {
            snap.auroral_oval_lat_deg = v;
        }
        if let Some(v) = q42_f64(idx, STAGE4_URI, "gaecEzGroundVm") {
            snap.gaec_ez_vm = v;
        }
        if let Some(v) = q42_f64(idx, STAGE4_URI, "gaecJzPaM2") {
            snap.gaec_jz_pa_m2 = v;
        }
        if let Some(v) = q42_f64(idx, STAGE4_URI, "forbushDecreasePct") {
            snap.forbush_decrease_pct = v;
        }
        if let Some(v) = q42_u8(idx, STAGE5_URI, "regionalKIndex") {
            snap.regional_k_index = v;
        }
        if let Some(v) = q42_f64(idx, STAGE5_URI, "groundDbDtNtS") {
            snap.ground_db_dt_nt_s = v;
        }
        if let Some(v) = q42_f64(idx, STAGE5_URI, "telluricGeoelectricFieldVm") {
            snap.telluric_e_vm = v;
        }

        snap.hydrated_from_q42 = hits > 0;
        snap
    }

    /// Return a view of this snapshot projected onto the selected interactive mode.
    pub fn for_mode(&self, mode: SpaceWeatherMode) -> Self {
        match mode {
            SpaceWeatherMode::Cycle25BenchmarkStorm => {
                let mut storm = self.clone();
                storm.mode = SpaceWeatherMode::Cycle25BenchmarkStorm;
                storm
            }
            SpaceWeatherMode::QuietSolarWind => {
                let mut quiet = Self::quiet_solar_wind();
                quiet.solar_cycle = self.solar_cycle;
                quiet.sunspot_number = self.sunspot_number;
                quiet.f107_sfu = self.f107_sfu;
                quiet.hydrated_from_q42 = self.hydrated_from_q42;
                quiet.emf_verified = self.emf_verified;
                quiet
            }
        }
    }

    pub fn aurora_australis_active(&self) -> bool {
        self.kp_index >= 5.0
    }

    pub fn l1_summary(&self) -> String {
        format!(
            "L1 Solar Wind: {:.0} km/s | IMF Bz {:+.1} nT | Magnetopause {:.2} Re",
            self.solar_wind_km_s, self.imf_bz_nt, self.magnetopause_re
        )
    }

    pub fn canberra_aurora_badge(&self) -> String {
        if self.kp_index >= 7.0 {
            format!(
                "Canberra / Mount Stromlo Aurora Australis ACTIVE (G{}, K{}, dB/dt {:.1} nT/s, GIC {:.2} V/m)",
                self.noaa_g_scale, self.regional_k_index, self.ground_db_dt_nt_s, self.telluric_e_vm
            )
        } else if self.kp_index >= 5.0 {
            format!(
                "Canberra / Mount Stromlo Aurora Australis POSSIBLE (G{}, K{}, GIC {:.2} V/m)",
                self.noaa_g_scale, self.regional_k_index, self.telluric_e_vm
            )
        } else {
            format!(
                "Canberra / Mount Stromlo Quiet (K{}, dB/dt {:.1} nT/s, GIC {:.2} V/m)",
                self.regional_k_index, self.ground_db_dt_nt_s, self.telluric_e_vm
            )
        }
    }

    pub fn geomag_summary(&self) -> String {
        format!(
            "Geomagnetic: Kp {:.1} (G{}) | Dst {:.0} nT | F10.7 {:.1} sfu | {}",
            self.kp_index,
            self.noaa_g_scale,
            self.dst_nt,
            self.f107_sfu,
            self.canberra_aurora_badge()
        )
    }

    pub fn mode_summary(&self) -> String {
        match self.mode {
            SpaceWeatherMode::QuietSolarWind => format!(
                "Quiet Kp {:.1} · Bz {:+.1} nT · {:.0} km/s",
                self.kp_index, self.imf_bz_nt, self.solar_wind_km_s
            ),
            SpaceWeatherMode::Cycle25BenchmarkStorm => format!(
                "G{} Storm Kp {:.1} · Bz {:+.1} nT · {:.0} km/s · Aurora Australis Active",
                self.noaa_g_scale, self.kp_index, self.imf_bz_nt, self.solar_wind_km_s
            ),
        }
    }
}

thread_local! {
    static SWX_MODE: Cell<SpaceWeatherMode> = const { Cell::new(SpaceWeatherMode::Cycle25BenchmarkStorm) };
    static SWX_HYDRATED: RefCell<SpaceWeatherSnapshot> = RefCell::new(SpaceWeatherSnapshot::cycle25_benchmark_default());
    static STAR_LABELS_VISIBLE: Cell<bool> = const { Cell::new(true) };
    static LAST_EMF_HEADER: Cell<Option<EmfHeaderSummary>> = const { Cell::new(None) };
}

pub fn current_mode() -> SpaceWeatherMode {
    SWX_MODE.with(Cell::get)
}

pub fn set_mode(mode: SpaceWeatherMode) {
    SWX_MODE.with(|cell| cell.set(mode));
}

pub fn toggle_mode() -> SpaceWeatherMode {
    let next = current_mode().toggle();
    set_mode(next);
    next
}

pub fn current_snapshot() -> SpaceWeatherSnapshot {
    let mode = current_mode();
    SWX_HYDRATED.with(|snap| snap.borrow().for_mode(mode))
}

pub fn hydrate_from_quin_index(idx: &super::super::knowledge::QuinIndex) -> SpaceWeatherSnapshot {
    let mut parsed = SpaceWeatherSnapshot::from_quin_index(idx);
    if LAST_EMF_HEADER.with(Cell::get).is_some() {
        parsed.emf_verified = true;
    }
    SWX_HYDRATED.with(|snap| {
        *snap.borrow_mut() = parsed.clone();
    });
    parsed.for_mode(current_mode())
}

pub fn mark_emf_verified(summary: EmfHeaderSummary) {
    LAST_EMF_HEADER.with(|cell| cell.set(Some(summary)));
    SWX_HYDRATED.with(|snap| {
        snap.borrow_mut().emf_verified = true;
    });
}

pub fn emf_header_summary() -> Option<EmfHeaderSummary> {
    LAST_EMF_HEADER.with(Cell::get)
}

pub fn star_labels_visible() -> bool {
    STAR_LABELS_VISIBLE.with(Cell::get)
}

pub fn set_star_labels_visible(visible: bool) {
    STAR_LABELS_VISIBLE.with(|cell| cell.set(visible));
}

pub fn toggle_star_labels() -> bool {
    let next = !star_labels_visible();
    set_star_labels_visible(next);
    next
}

fn q42_raw(idx: &super::super::knowledge::QuinIndex, subject: &str, pred_local: &str) -> Vec<String> {
    let pred_uri = format!("{SWX_NS}{pred_local}");
    let bracket_s = format!("<{subject}>");
    let bracket_p = format!("<{pred_uri}>");
    let mut hits = idx.many(&bracket_s, &bracket_p);
    if hits.is_empty() {
        hits = idx.many(subject, &pred_uri);
    }
    hits
}

fn strip_rdf_literal(raw: &str) -> String {
    let t = raw.trim();
    let head = match t.split_once("\"^^") {
        Some((lit, _)) => format!("{lit}\""),
        None => t.to_string(),
    };
    let h = head.trim();
    if h.starts_with('"') {
        if let Ok(unquoted) = serde_json::from_str::<String>(h) {
            return unquoted;
        }
        if h.len() >= 2 && h.ends_with('"') {
            return h[1..h.len() - 1].to_string();
        }
    }
    h.to_string()
}

fn q42_f64(idx: &super::super::knowledge::QuinIndex, subject: &str, pred_local: &str) -> Option<f64> {
    q42_raw(idx, subject, pred_local)
        .into_iter()
        .find_map(|raw| {
            let clean = strip_rdf_literal(&raw);
            let n = clean.trim().parse::<f64>().ok()?;
            n.is_finite().then_some(n)
        })
}

fn q42_u32(idx: &super::super::knowledge::QuinIndex, subject: &str, pred_local: &str) -> Option<u32> {
    q42_f64(idx, subject, pred_local).and_then(|n| {
        if n >= 0.0 && n <= u32::MAX as f64 && n.fract() == 0.0 {
            Some(n as u32)
        } else {
            None
        }
    })
}

fn q42_u8(idx: &super::super::knowledge::QuinIndex, subject: &str, pred_local: &str) -> Option<u8> {
    q42_f64(idx, subject, pred_local).and_then(|n| {
        if n >= 0.0 && n <= u8::MAX as f64 && n.fract() == 0.0 {
            Some(n as u8)
        } else {
            None
        }
    })
}

/// Dispatch a bubbling `CustomEvent` on `document` so `play.rs` `window` listeners receive it.
#[cfg(target_arch = "wasm32")]
pub fn emit_custom_event_json(name: &str, detail_json: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else {
        return;
    };
    let Ok(detail_js) = js_sys::JSON::parse(detail_json) else {
        return;
    };
    let Ok(ctor_val) = js_sys::Reflect::get(&window, &"CustomEvent".into()) else {
        return;
    };
    let Ok(ctor) = ctor_val.dyn_into::<js_sys::Function>() else {
        return;
    };
    let init = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&init, &"detail".into(), &detail_js);
    let _ = js_sys::Reflect::set(&init, &"bubbles".into(), &JsValue::TRUE);
    let _ = js_sys::Reflect::set(&init, &"composed".into(), &JsValue::TRUE);
    let args = js_sys::Array::of2(&JsValue::from_str(name), &init);
    if let Ok(ev_val) = js_sys::Reflect::construct(&ctor, &args) {
        if let Ok(ev) = ev_val.dyn_into::<web_sys::Event>() {
            let _ = doc.dispatch_event(&ev);
        }
    }
}

/// Render or hide the non-blocking CSS/SVG Aurora Australis curtain (`#webizen-aurora-australis`).
#[cfg(target_arch = "wasm32")]
pub fn sync_aurora_veil(active: bool, kp_index: f64, in_space: bool) {
    thread_local! {
        static LAST_AURORA_KEY: Cell<Option<(bool, i32, bool)>> = const { Cell::new(None) };
    }
    let kp_bucket = if kp_index.is_finite() {
        (kp_index * 10.0).round() as i32
    } else {
        0
    };
    let show = active && kp_index.is_finite() && kp_index >= 5.0;
    let key = (show, if show { kp_bucket } else { 0 }, in_space);
    if LAST_AURORA_KEY.with(|c| c.get() == Some(key)) {
        return;
    }

    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else {
        return;
    };
    if !show && doc.get_element_by_id(AURORA_VEIL_ID).is_none() {
        LAST_AURORA_KEY.with(|c| c.set(Some(key)));
        return;
    }
    let veil: Element = if let Some(existing) = doc.get_element_by_id(AURORA_VEIL_ID) {
        existing
    } else {
        let Ok(el) = doc.create_element("div") else {
            return;
        };
        el.set_id(AURORA_VEIL_ID);
        let _ = el.set_attribute("aria-hidden", "true");
        let Some(body) = doc.body() else {
            return;
        };
        if body.append_child(&el).is_err() {
            return;
        }
        el
    };
    LAST_AURORA_KEY.with(|c| c.set(Some(key)));

    if !show {
        let _ = veil.set_attribute("hidden", "");
        let _ = veil.set_attribute(
            "style",
            "position:fixed;inset:0;z-index:2;pointer-events:none;opacity:0;",
        );
        return;
    }

    let strength = ((kp_index - 5.0) / 4.0).clamp(0.25, 1.0);
    let emerald_a = 0.09 + 0.13 * strength;
    let crimson_a = 0.06 + 0.10 * strength;
    let limb_offset = if in_space { "86%" } else { "82%" };
    let height_css = if in_space { "42vh" } else { "36vh" };

    let _ = veil.remove_attribute("hidden");
    let _ = veil.set_attribute("data-kp", &format!("{kp_index:.1}"));
    let _ = veil.set_attribute("data-regime", if in_space { "space" } else { "ground" });
    let _ = veil.set_attribute(
        "style",
        &format!(
            "position:fixed;left:0;right:0;top:auto;bottom:0;height:{height_css};z-index:2;pointer-events:none;overflow:hidden;opacity:1;mix-blend-mode:screen;background:radial-gradient(115% 75% at 50% {limb_offset}, rgba(32, 235, 148, {emerald_a:.3}) 0%, rgba(214, 58, 168, {crimson_a:.3}) 46%, rgba(8, 12, 18, 0.0) 78%);"
        ),
    );
    let svg_markup = format!(
        "<svg viewBox=\"0 0 1200 400\" preserveAspectRatio=\"none\" style=\"width:100%;height:100%;display:block;pointer-events:none;\"><defs><linearGradient id=\"aurora-curtain-grad\" x1=\"0\" y1=\"1\" x2=\"0\" y2=\"0\"><stop offset=\"0%\" stop-color=\"rgba(32, 235, 148, {emerald_a:.3})\"/><stop offset=\"55%\" stop-color=\"rgba(32, 235, 148, {em_mid:.3})\"/><stop offset=\"88%\" stop-color=\"rgba(214, 58, 168, {crimson_a:.3})\"/><stop offset=\"100%\" stop-color=\"rgba(214, 58, 168, 0)\"/></linearGradient></defs><path d=\"M0,340 Q220,180 460,270 T920,210 T1200,290 L1200,400 L0,400 Z\" fill=\"url(#aurora-curtain-grad)\" opacity=\"0.68\"/><path d=\"M0,360 Q310,140 620,250 T1200,230 L1200,400 L0,400 Z\" fill=\"url(#aurora-curtain-grad)\" opacity=\"0.42\"/></svg>",
        em_mid = emerald_a * 0.55,
    );
    veil.set_inner_html(&svg_markup);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn sample_q42_index() -> super::super::super::knowledge::QuinIndex {
        let mut index: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        let mut add = |s: &str, p: &str, o: &str| {
            index
                .entry((format!("<{s}>"), format!("<{SWX_NS}{p}>")))
                .or_default()
                .push(o.to_string());
        };
        add(
            ROOT_URI,
            "solarCycle",
            "\"25\"^^<http://www.w3.org/2001/XMLSchema#integer>",
        );
        add(
            ROOT_URI,
            "sunspotNumber",
            "\"94.48419952392578\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            ROOT_URI,
            "f107RadioFluxSfu",
            "\"143.58737182617188\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE2_URI,
            "solarWindSpeedKmS",
            "\"680.0\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE2_URI,
            "protonDensityCm3",
            "\"14.0\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE2_URI,
            "dynamicPressureNpa",
            "\"10.8318\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE2_URI,
            "imfBzGSM",
            "\"-14.8\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE2_URI,
            "magnetopauseStandoffRe",
            "\"6.3738\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE2_URI,
            "bowShockRe",
            "\"9.6634\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE2_URI,
            "dstIndexNt",
            "\"-298.4\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE2_URI,
            "kpIndex",
            "\"9.0\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE2_URI,
            "noaaGScale",
            "\"5\"^^<http://www.w3.org/2001/XMLSchema#integer>",
        );
        add(
            STAGE3_URI,
            "birkelandCurrentMomentAm",
            "\"1400000.0\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE3_URI,
            "tecTecu",
            "\"38.49\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE3_URI,
            "auroralOvalEquatorwardLatDeg",
            "\"47.6\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE4_URI,
            "gaecEzGroundVm",
            "\"-130.0\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE4_URI,
            "gaecJzPaM2",
            "\"2.4\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE4_URI,
            "forbushDecreasePct",
            "\"4.8\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE5_URI,
            "regionalKIndex",
            "\"6\"^^<http://www.w3.org/2001/XMLSchema#integer>",
        );
        add(
            STAGE5_URI,
            "groundDbDtNtS",
            "\"42.5\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        add(
            STAGE5_URI,
            "telluricGeoelectricFieldVm",
            "\"1.85\"^^<http://www.w3.org/2001/XMLSchema#double>",
        );
        super::super::knowledge::QuinIndex { index, rows: 21 }
    }

    #[test]
    fn hydrates_cycle25_storm_from_quin_index_and_toggles_modes() {
        let idx = sample_q42_index();
        let snap = SpaceWeatherSnapshot::from_quin_index(&idx);
        assert!(snap.hydrated_from_q42);
        assert_eq!(snap.solar_cycle, 25);
        assert!((snap.solar_wind_km_s - 680.0).abs() < 1e-6);
        assert!((snap.imf_bz_nt - (-14.8)).abs() < 1e-6);
        assert!((snap.kp_index - 9.0).abs() < 1e-6);
        assert_eq!(snap.noaa_g_scale, 5);
        assert!((snap.magnetopause_re - 6.3738).abs() < 1e-6);
        assert!((snap.dst_nt - (-298.4)).abs() < 1e-6);
        assert!((snap.f107_sfu - 143.587_371_826_171_88).abs() < 1e-6);
        assert_eq!(snap.regional_k_index, 6);
        assert!((snap.telluric_e_vm - 1.85).abs() < 1e-6);
        assert!(snap.aurora_australis_active());
        assert!(snap.canberra_aurora_badge().contains("Aurora Australis ACTIVE"));

        let quiet = snap.for_mode(SpaceWeatherMode::QuietSolarWind);
        assert_eq!(quiet.mode, SpaceWeatherMode::QuietSolarWind);
        assert!(!quiet.aurora_australis_active());
        assert!((quiet.kp_index - 2.3).abs() < 1e-6);
        assert!((quiet.imf_bz_nt - 2.1).abs() < 1e-6);
        assert!((quiet.solar_wind_km_s - 385.0).abs() < 1e-6);
        assert!(quiet.mode_summary().contains("Quiet Kp 2.3"));

        let storm = quiet.for_mode(SpaceWeatherMode::Cycle25BenchmarkStorm);
        assert!(storm.aurora_australis_active());
        assert!(storm.mode_summary().contains("G5 Storm Kp 9.0"));
    }

    #[test]
    fn verify_emf_header_accepts_q42emf64_v4_prefix_and_rejects_corrupt() {
        let mut hdr = [0u8; 64];
        hdr[0..8].copy_from_slice(EMF_MAGIC);
        hdr[8..10].copy_from_slice(&4u16.to_le_bytes());
        hdr[10..12].copy_from_slice(&128u16.to_le_bytes());
        hdr[12..16].copy_from_slice(&0u32.to_le_bytes());
        hdr[16..24].copy_from_slice(&4_205_952u64.to_le_bytes());
        hdr[24..32].copy_from_slice(&128u64.to_le_bytes());
        hdr[32..36].copy_from_slice(&64u32.to_le_bytes());
        hdr[36..38].copy_from_slice(&128u16.to_le_bytes());
        hdr[38..40].copy_from_slice(&1u16.to_le_bytes());
        hdr[40..48].copy_from_slice(&8320u64.to_le_bytes());
        hdr[48..56].copy_from_slice(&3312u64.to_le_bytes());

        let parsed = verify_emf_header(&hdr).expect("valid Q42EMF64 v4 header");
        assert_eq!(parsed.version, 4);
        assert_eq!(parsed.header_bytes, 128);
        assert_eq!(parsed.file_bytes, 4_205_952);
        assert_eq!(parsed.brick_count, 64);
        assert_eq!(parsed.metadata_offset, 8320);
        assert_eq!(parsed.metadata_len, 3312);

        let mut bad_magic = hdr;
        bad_magic[0] = b'X';
        assert!(verify_emf_header(&bad_magic).is_none());
        assert!(verify_emf_header(&hdr[..32]).is_none());
    }

    #[test]
    fn policy_no_banned_tokens_in_space_weather_copy() {
        let snap = SpaceWeatherSnapshot::cycle25_benchmark_default();
        let quiet = snap.for_mode(SpaceWeatherMode::QuietSolarWind);
        let banned_vocab = [
            concat!("tes", "la"),
            concat!("space", "x"),
            concat!("el", "on"),
            concat!("sover", "eign"),
        ];
        for text in [
            VOLUME_URL,
            EMF_URL,
            snap.l1_summary().as_str(),
            snap.geomag_summary().as_str(),
            snap.mode_summary().as_str(),
            quiet.mode_summary().as_str(),
        ] {
            let low = text.to_ascii_lowercase();
            for needle in banned_vocab {
                assert!(!low.contains(needle), "banned token {needle} in {text}");
            }
        }
    }
}
