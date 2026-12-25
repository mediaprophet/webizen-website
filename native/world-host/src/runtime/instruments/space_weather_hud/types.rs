//! Space Weather HUD data types, `Q42EMF64` header verifier, and `QuinIndex` hydrator.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    EMF_MAGIC, ROOT_URI, STAGE1_URI, STAGE2_URI, STAGE3_URI, STAGE4_URI, STAGE5_URI, SWX_NS,
};
use crate::runtime::knowledge::QuinIndex;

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
    pub fn from_quin_index(idx: &QuinIndex) -> Self {
        let mut snap = Self::cycle25_benchmark_default();
        let mut hits = 0usize;

        if let Some(v) =
            q42_u32(idx, ROOT_URI, "solarCycle").or_else(|| q42_u32(idx, STAGE1_URI, "solarCycle"))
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

fn q42_raw(idx: &QuinIndex, subject: &str, pred_local: &str) -> Vec<String> {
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

fn q42_f64(idx: &QuinIndex, subject: &str, pred_local: &str) -> Option<f64> {
    q42_raw(idx, subject, pred_local)
        .into_iter()
        .find_map(|raw| {
            let clean = strip_rdf_literal(&raw);
            let n = clean.trim().parse::<f64>().ok()?;
            n.is_finite().then_some(n)
        })
}

fn q42_u32(idx: &QuinIndex, subject: &str, pred_local: &str) -> Option<u32> {
    q42_f64(idx, subject, pred_local).and_then(|n| {
        if n >= 0.0 && n <= u32::MAX as f64 && n.fract() == 0.0 {
            Some(n as u32)
        } else {
            None
        }
    })
}

fn q42_u8(idx: &QuinIndex, subject: &str, pred_local: &str) -> Option<u8> {
    q42_f64(idx, subject, pred_local).and_then(|n| {
        if n >= 0.0 && n <= u8::MAX as f64 && n.fract() == 0.0 {
            Some(n as u8)
        } else {
            None
        }
    })
}
