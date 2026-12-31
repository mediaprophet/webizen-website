// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Four-stratum bitemporal Earth clock (`1788..=2050`) wrapping `plenum_world::BitemporalEarthClock`.
//!
//! Stratum partitions across `[1788.0, 2050.0]`:
//! - `<= 1788.0` -> `DeepTimePre1788` (matches `BitemporalEarthClock::from_legacy_epoch("pre-1788")`)
//! - `(1788.0, 1901.0)` -> `Colonial1788_1900`
//! - `[1901.0, 2026.0)` -> `CivicModern1901_2025`
//! - `>= 2026.0` -> `ProjectedFutures2026_2050`

use crate::runtime::plenum_world::{BitemporalEarthClock, ScenarioBranch};
use serde::{Deserialize, Serialize};

pub const BITEMPORAL_MIN_YEAR: f64 = 1788.0;
pub const BITEMPORAL_MAX_YEAR: f64 = 2050.0;
pub const BITEMPORAL_DEFAULT_YEAR: f64 = 2026.0;
pub const BITEMPORAL_DEFAULT_TX_UNIX_S: i64 = 1_798_000_000;

/// Canonical four temporal strata spanning `1788..=2050`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TemporalStratum {
    DeepTimePre1788,
    Colonial1788_1900,
    CivicModern1901_2025,
    ProjectedFutures2026_2050,
}

/// Normalized blend weights across the four temporal strata (sum to `1.0`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StratumBlendWeights {
    pub deep_time_custodial: f32,
    pub colonial_survey: f32,
    pub civic_modern: f32,
    pub projected_future: f32,
}

impl TemporalStratum {
    pub fn from_year(year: f64) -> Self {
        let clamped = if year.is_finite() {
            year.clamp(BITEMPORAL_MIN_YEAR, BITEMPORAL_MAX_YEAR)
        } else {
            BITEMPORAL_DEFAULT_YEAR
        };
        if clamped <= BITEMPORAL_MIN_YEAR {
            Self::DeepTimePre1788
        } else if clamped < 1901.0 {
            Self::Colonial1788_1900
        } else if clamped < 2026.0 {
            Self::CivicModern1901_2025
        } else {
            Self::ProjectedFutures2026_2050
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DeepTimePre1788 => "DeepTimePre1788",
            Self::Colonial1788_1900 => "Colonial1788_1900",
            Self::CivicModern1901_2025 => "CivicModern1901_2025",
            Self::ProjectedFutures2026_2050 => "ProjectedFutures2026_2050",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::DeepTimePre1788 => "Deep Time & Pre-1788 Custodial Country",
            Self::Colonial1788_1900 => "1788-1900 Colonial Mapping & Pastoral Surveys",
            Self::CivicModern1901_2025 => "1901-2025 Civic Infrastructure & Measured Surveys",
            Self::ProjectedFutures2026_2050 => "2026-2050 Projected Ecological & Commons Futures",
        }
    }

    pub const fn year_range(self) -> (f64, f64) {
        match self {
            Self::DeepTimePre1788 => (BITEMPORAL_MIN_YEAR, BITEMPORAL_MIN_YEAR),
            Self::Colonial1788_1900 => (1789.0, 1900.0),
            Self::CivicModern1901_2025 => (1901.0, 2025.0),
            Self::ProjectedFutures2026_2050 => (2026.0, BITEMPORAL_MAX_YEAR),
        }
    }

    pub const fn default_branch(self) -> ScenarioBranch {
        match self {
            Self::ProjectedFutures2026_2050 => ScenarioBranch::CooperativeCommons2050,
            _ => ScenarioBranch::EmpiricalBaseline,
        }
    }

    pub fn blend_weights(self, progress_01: f64) -> StratumBlendWeights {
        let p = progress_01.clamp(0.0, 1.0) as f32;
        match self {
            Self::DeepTimePre1788 => StratumBlendWeights {
                deep_time_custodial: 1.0,
                colonial_survey: 0.0,
                civic_modern: 0.0,
                projected_future: 0.0,
            },
            Self::Colonial1788_1900 => StratumBlendWeights {
                deep_time_custodial: 0.45 - 0.15 * p,
                colonial_survey: 0.55 + 0.15 * p,
                civic_modern: 0.0,
                projected_future: 0.0,
            },
            Self::CivicModern1901_2025 => StratumBlendWeights {
                deep_time_custodial: 0.18,
                colonial_survey: (1.0 - p) * 0.22,
                civic_modern: 0.60 + p * 0.22,
                projected_future: 0.0,
            },
            Self::ProjectedFutures2026_2050 => StratumBlendWeights {
                deep_time_custodial: 0.16,
                colonial_survey: 0.0,
                civic_modern: (1.0 - p) * 0.42,
                projected_future: 0.42 + p * 0.42,
            },
        }
    }

    pub fn recommended_layers(self) -> Vec<&'static str> {
        match self {
            Self::DeepTimePre1788 => vec![
                "topo-contours",
                "hydrology",
                "slga-soils",
                "civics-custodianship",
                "bitemporal-strata",
            ],
            Self::Colonial1788_1900 => vec![
                "topo-contours",
                "hydrology",
                "biosphere-ala-gbif",
                "civics-custodianship",
                "bitemporal-strata",
            ],
            Self::CivicModern1901_2025 => vec![
                "osm-vector",
                "satellite-aerial",
                "topo-contours",
                "hydrology",
                "slga-soils",
                "biosphere-ala-gbif",
                "civic-choropleths",
                "civics-custodianship",
                "bitemporal-strata",
            ],
            Self::ProjectedFutures2026_2050 => vec![
                "osm-vector",
                "hydrology",
                "biosphere-ala-gbif",
                "civic-choropleths",
                "civics-custodianship",
                "bitemporal-strata",
            ],
        }
    }
}

/// Parse an optional scenario branch slug (`empirical_baseline`, `cooperative_commons_2050`, etc.).
pub fn parse_scenario_branch(raw: &str) -> Option<ScenarioBranch> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "empirical" | "empirical_baseline" | "baseline" => Some(ScenarioBranch::EmpiricalBaseline),
        "commons" | "cooperative_commons_2050" | "2050" => {
            Some(ScenarioBranch::CooperativeCommons2050)
        }
        "drought" | "drought_stress_regime" => Some(ScenarioBranch::DroughtStressRegime),
        "flood" | "storm_flood_regime" => Some(ScenarioBranch::StormFloodRegime),
        _ => None,
    }
}

/// Evaluated state of the `1788..=2050` four-stratum bitemporal clock.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StratumEvaluation {
    pub requested_year: f64,
    pub clamped_year: f64,
    pub was_clamped: bool,
    pub stratum: TemporalStratum,
    pub stratum_name: String,
    pub stratum_label: String,
    pub stratum_progress_01: f64,
    pub blend_weights: StratumBlendWeights,
    pub tai_seconds: i64,
    pub transaction_unix_s: i64,
    pub scenario_branch: ScenarioBranch,
    pub historical_survey_weight: f32,
    pub modern_infrastructure_weight: f32,
    pub custodial_country_visibility: f32,
    pub projection_uncertainty_01: f32,
    pub recommended_layers: Vec<&'static str>,
}

/// Mutable state wrapper for the composable Open Earth bitemporal clock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BitemporalClockState {
    pub clock: BitemporalEarthClock,
    pub stratum: TemporalStratum,
    pub requested_year: f64,
    pub scrub_count: u64,
}

impl Default for BitemporalClockState {
    fn default() -> Self {
        let clock = BitemporalEarthClock::new(
            BITEMPORAL_DEFAULT_YEAR,
            BITEMPORAL_DEFAULT_TX_UNIX_S,
            ScenarioBranch::EmpiricalBaseline,
        );
        Self {
            stratum: TemporalStratum::from_year(clock.valid_year),
            clock,
            requested_year: BITEMPORAL_DEFAULT_YEAR,
            scrub_count: 0,
        }
    }
}

impl BitemporalClockState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_year(&mut self, year: f64, tx_unix_s: i64) -> Result<StratumEvaluation, String> {
        if !year.is_finite() {
            return Err("Bitemporal year must be a finite number".into());
        }
        let stratum = TemporalStratum::from_year(year);
        self.set_year_with_branch(year, stratum.default_branch(), tx_unix_s)
    }

    pub fn set_year_with_branch(
        &mut self,
        year: f64,
        branch: ScenarioBranch,
        tx_unix_s: i64,
    ) -> Result<StratumEvaluation, String> {
        if !year.is_finite() {
            return Err("Bitemporal year must be a finite number".into());
        }
        self.requested_year = year;
        self.clock = BitemporalEarthClock::new(year, tx_unix_s, branch);
        self.stratum = TemporalStratum::from_year(self.clock.valid_year);
        self.scrub_count = self.scrub_count.saturating_add(1);
        Ok(self.evaluate())
    }

    pub fn set_legacy_epoch(&mut self, raw: &str, tx_unix_s: i64) -> StratumEvaluation {
        self.clock = BitemporalEarthClock::from_legacy_epoch(raw, tx_unix_s);
        self.requested_year = self.clock.valid_year;
        self.stratum = TemporalStratum::from_year(self.clock.valid_year);
        self.scrub_count = self.scrub_count.saturating_add(1);
        self.evaluate()
    }

    pub fn evaluate(&self) -> StratumEvaluation {
        let clamped_year = self.clock.valid_year;
        let stratum = TemporalStratum::from_year(clamped_year);
        let (lo, hi) = stratum.year_range();
        let progress_01 = if (hi - lo).abs() <= f64::EPSILON {
            0.0
        } else {
            ((clamped_year - lo) / (hi - lo)).clamp(0.0, 1.0)
        };
        let blend_weights = stratum.blend_weights(progress_01);
        let projection_uncertainty_01 = match stratum {
            TemporalStratum::ProjectedFutures2026_2050 => (progress_01 * 0.85) as f32,
            _ => 0.0,
        };
        let custodial_country_visibility = match stratum {
            TemporalStratum::DeepTimePre1788 => 1.0,
            TemporalStratum::Colonial1788_1900 => 0.85,
            TemporalStratum::CivicModern1901_2025 => 0.55,
            TemporalStratum::ProjectedFutures2026_2050 => 0.65,
        };
        let historical_survey_weight = match stratum {
            TemporalStratum::DeepTimePre1788 => 0.15,
            TemporalStratum::Colonial1788_1900 => 1.0,
            TemporalStratum::CivicModern1901_2025 => (1.0 - progress_01 as f32) * 0.45,
            TemporalStratum::ProjectedFutures2026_2050 => 0.0,
        };
        let modern_infrastructure_weight = match stratum {
            TemporalStratum::DeepTimePre1788 => 0.0,
            TemporalStratum::Colonial1788_1900 => (progress_01 as f32) * 0.25,
            TemporalStratum::CivicModern1901_2025 => 0.35 + (progress_01 as f32) * 0.65,
            TemporalStratum::ProjectedFutures2026_2050 => 1.0,
        };

        StratumEvaluation {
            requested_year: self.requested_year,
            clamped_year,
            was_clamped: (self.requested_year - clamped_year).abs() > 1.0e-6,
            stratum,
            stratum_name: stratum.as_str().to_string(),
            stratum_label: stratum.label().to_string(),
            stratum_progress_01: progress_01,
            blend_weights,
            tai_seconds: self.clock.valid_time_tai_s(),
            transaction_unix_s: self.clock.transaction_unix_s,
            scenario_branch: self.clock.scenario_branch,
            historical_survey_weight,
            modern_infrastructure_weight,
            custodial_country_visibility,
            projection_uncertainty_01,
            recommended_layers: stratum.recommended_layers(),
        }
    }
}
