//! Epistemic provenance classes and bitemporal terrain cell confidence evaluation.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::plenum_world::{BitemporalEarthClock, PlenumWorld, ScenarioBranch};
use serde::{Deserialize, Serialize};

/// Non-destructive epistemic provenance class for any asset placed over OCS coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EpistemicClass {
    /// Observed / surveyed real-world base-coat.
    Empirical,
    /// Ecologically or physically inferred from empirical terrain/climate.
    ModelEstimate,
    /// Proposed community grounds or architectural design.
    Hypothesis,
    /// Structured civics.au what-if scenario branch.
    Counterfactual,
    /// Creative / imaginative realm segregated from objective context.
    Fictional,
}

impl EpistemicClass {
    /// Canonical uppercase badge label for HUD and manifest serialization.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Empirical => "EMPIRICAL",
            Self::ModelEstimate => "MODEL ESTIMATE",
            Self::Hypothesis => "HYPOTHESIS",
            Self::Counterfactual => "COUNTERFACTUAL",
            Self::Fictional => "FICTIONAL",
        }
    }

    /// Human-readable epistemic contract description.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Empirical => "Observed / surveyed real-world base-coat",
            Self::ModelEstimate => {
                "Ecologically or physically inferred from empirical terrain/climate"
            }
            Self::Hypothesis => "Proposed community grounds or architectural design",
            Self::Counterfactual => "Structured civics.au what-if scenario branch",
            Self::Fictional => "Creative / imaginative realm segregated from objective context",
        }
    }

    /// True when this layer represents the immutable surveyed reality base-coat.
    pub const fn is_objective_base_coat(self) -> bool {
        matches!(self, Self::Empirical)
    }

    /// True when this layer must remain segregated from objective empirical context.
    pub const fn is_segregated_fiction(self) -> bool {
        matches!(self, Self::Fictional)
    }

    /// All five epistemic classes in canonical layering order (base-coat to fiction).
    pub const fn all() -> [Self; 5] {
        [
            Self::Empirical,
            Self::ModelEstimate,
            Self::Hypothesis,
            Self::Counterfactual,
            Self::Fictional,
        ]
    }

    /// Decode an [`EpistemicClass`] from a `.q42` / `CBLD` / EMF Schema 134 vocabulary token.
    pub fn from_token(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "empirical"
            | "measured-gis"
            | "calibratedmeasurement"
            | "calibrated-measurement" => Some(Self::Empirical),
            "model-estimate"
            | "model estimate"
            | "modelestimate"
            | "vis-only"
            | "biophysical-prospect"
            | "authored-artwork" => Some(Self::ModelEstimate),
            "hypothesis" | "proposal" => Some(Self::Hypothesis),
            "counterfactual" => Some(Self::Counterfactual),
            "fictional" | "fiction" => Some(Self::Fictional),
            _ => None,
        }
    }

    /// Map an EMF Schema 134 binary epistemic band code (`0..=7`) to [`EpistemicClass`].
    pub const fn from_emf_schema_134_code(code: u8) -> Self {
        match code {
            2 | 3 => Self::Empirical,         // CalibratedMeasurement | EMPIRICAL
            0 | 1 | 4 => Self::ModelEstimate, // VIS_ONLY | BIOPHYSICAL_PROSPECT | MODEL_ESTIMATE
            5 => Self::Hypothesis,            // HYPOTHESIS
            6 => Self::Counterfactual,        // COUNTERFACTUAL
            7 => Self::Fictional,             // FICTIONAL
            _ => Self::ModelEstimate,
        }
    }
}

/// Resolve an asset's [`EpistemicClass`] strictly from its `.q42` / `.10d` (`CBLD` or EMF Schema 134)
/// metadata rather than hardcoded Rust vehicle/asset ID prefixes.
///
/// Unrecognized or omitted tokens default conservatively to [`EpistemicClass::ModelEstimate`] so
/// unverified assets are never falsely elevated to [`EpistemicClass::Empirical`].
pub fn resolve_asset_epistemic(
    declared_token: Option<&str>,
    emf_schema_134_code: Option<u8>,
) -> EpistemicClass {
    if let Some(tok) = declared_token {
        if let Some(cls) = EpistemicClass::from_token(tok) {
            return cls;
        }
    }
    if let Some(code) = emf_schema_134_code {
        return EpistemicClass::from_emf_schema_134_code(code);
    }
    EpistemicClass::ModelEstimate
}

/// Per-cell terrain, hydrology & substrate epistemic provenance tier (`WP-23`, `EARTH-05`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpistemicConfidence {
    /// Empirically surveyed modern LiDAR / bathymetric / geodetic DEM cell (e.g. GA ELVIS `1 m`
    /// LiDAR within `2013..=2026.5` on `ScenarioBranch::EmpiricalBaseline`).
    SurveyedLidar,
    /// Pre-survey historical geomorphological, fluvial, or pre-excavation regolith reconstruction
    /// (e.g. `valid_year < 2013.0` such as `1834` pre-road creek-bank or `1984` vintage camp era,
    /// or unsampled analytical fallback cells).
    HistoricalReconstruction,
    /// Forward bitemporal projection or structured civics.au counterfactual branch
    /// (`valid_year > 2026.5` or `scenario_branch != ScenarioBranch::EmpiricalBaseline`).
    ScenarioProjection,
}

impl EpistemicConfidence {
    pub const fn label(self) -> &'static str {
        match self {
            Self::SurveyedLidar => "SURVEYED LIDAR",
            Self::HistoricalReconstruction => "HISTORICAL RECONSTRUCTION",
            Self::ScenarioProjection => "SCENARIO PROJECTION",
        }
    }

    pub const fn to_epistemic_class(self) -> EpistemicClass {
        match self {
            Self::SurveyedLidar => EpistemicClass::Empirical,
            Self::HistoricalReconstruction => EpistemicClass::ModelEstimate,
            Self::ScenarioProjection => EpistemicClass::Counterfactual,
        }
    }

    /// Baseline quantitative confidence score in `[0.0, 1.0]`.
    pub const fn baseline_score_01(self) -> f32 {
        match self {
            Self::SurveyedLidar => 0.98,
            Self::HistoricalReconstruction => 0.74,
            Self::ScenarioProjection => 0.58,
        }
    }
}

/// Per-cell bitemporal epistemic provenance record computed for terrain/clipmap cells.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CellEpistemicProvenance {
    pub confidence: EpistemicConfidence,
    pub epistemic_class: EpistemicClass,
    pub confidence_score_01: f32,
    pub valid_year: f64,
    pub earthwork_weight_01: f32,
    pub has_surveyed_m64: bool,
}

/// Compute per-cell [`EpistemicConfidence`] from the active [`BitemporalEarthClock`],
/// whether a surveyed `Mode 0x02` `.m64` cell covers the coordinate, and Stratum 4 earthwork weight.
#[inline]
pub fn evaluate_cell_epistemic_confidence(
    clock: &BitemporalEarthClock,
    has_surveyed_m64_cell: bool,
    _active_earthwork_weight_01: f64,
) -> EpistemicConfidence {
    if clock.valid_year > 2026.5 || clock.scenario_branch != ScenarioBranch::EmpiricalBaseline {
        EpistemicConfidence::ScenarioProjection
    } else if has_surveyed_m64_cell && clock.valid_year >= 2013.0 {
        EpistemicConfidence::SurveyedLidar
    } else {
        EpistemicConfidence::HistoricalReconstruction
    }
}

/// Evaluate complete per-cell [`CellEpistemicProvenance`] at `(x, z)` against [`PlenumWorld`].
pub fn evaluate_plenum_cell_provenance(
    plenum: &PlenumWorld,
    x: f64,
    z: f64,
) -> CellEpistemicProvenance {
    let has_m64 = plenum.has_m64_coverage_at(x, z);
    let strata = plenum.sample_four_strata(x, z);
    let confidence = evaluate_cell_epistemic_confidence(
        &plenum.clock,
        has_m64,
        strata.earthwork_weight_01,
    );
    let score = match confidence {
        EpistemicConfidence::SurveyedLidar => 0.98_f32,
        EpistemicConfidence::HistoricalReconstruction => {
            // Confidence decays gently further back from modern survey records.
            let years_back = (2013.0 - plenum.clock.valid_year).max(0.0);
            let m64_bonus = if has_m64 { 0.12 } else { 0.0 };
            ((0.76 + m64_bonus) - (years_back / 450.0)).clamp(0.45, 0.89) as f32
        }
        EpistemicConfidence::ScenarioProjection => {
            let years_ahead = (plenum.clock.valid_year - 2026.0).max(0.0);
            (0.68 - (years_ahead / 180.0)).clamp(0.35, 0.68) as f32
        }
    };
    CellEpistemicProvenance {
        confidence,
        epistemic_class: confidence.to_epistemic_class(),
        confidence_score_01: score,
        valid_year: plenum.clock.valid_year,
        earthwork_weight_01: strata.earthwork_weight_01 as f32,
        has_surveyed_m64: has_m64,
    }
}
