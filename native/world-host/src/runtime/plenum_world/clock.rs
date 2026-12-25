//! Bitemporal Earth Clock and Scenario Branch (`WP-21`, `WP-23`, `EARTH-01..05`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

/// Scenario / counterfactual branch discriminant (`branch_q`) for bitemporal Earth evaluation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScenarioBranch {
    /// `q = 0`: Observed empirical / historical trajectory.
    #[default]
    EmpiricalBaseline,
    /// `q = 1`: 2027+ / 2050 cooperative commons microgrid, phytoremediation & riparian restoration.
    CooperativeCommons2050,
    /// `q = 2`: El Niño multi-year drought hydrological stress regime.
    DroughtStressRegime,
    /// `q = 3`: La Niña high-discharge montane flood pulse regime.
    StormFloodRegime,
    /// Arbitrary structured civics.au counterfactual branch identifier.
    Counterfactual(u16),
}

/// Unified Bitemporal Earth Clock normalizing all legacy epoch strings and calendar years
/// (`"present" | "nearFuture"`, `"Pre-2013" | "2013-2026" | "2027+"`, `"1788..=2050"`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BitemporalEarthClock {
    pub valid_year: f64,
    pub transaction_unix_s: i64,
    pub scenario_branch: ScenarioBranch,
}

impl Default for BitemporalEarthClock {
    fn default() -> Self {
        Self {
            valid_year: 2026.0,
            transaction_unix_s: 1_798_000_000,
            scenario_branch: ScenarioBranch::EmpiricalBaseline,
        }
    }
}

impl BitemporalEarthClock {
    pub fn new(
        valid_year: f64,
        transaction_unix_s: i64,
        scenario_branch: ScenarioBranch,
    ) -> Self {
        let clamped = if valid_year.is_finite() {
            valid_year.clamp(1788.0, 2050.0)
        } else {
            2026.0
        };
        Self {
            valid_year: clamped,
            transaction_unix_s,
            scenario_branch,
        }
    }

    /// Normalize all three legacy epoch vocabularies (`"present" | "nearFuture"`,
    /// `"Pre-2013" | "2013-2026" | "2027+"`, and calendar years `1788..=2050`, plus
    /// `"palaeo"`, `"pastoral"`, `"recent"`, `"1980s"`) into a canonical [`BitemporalEarthClock`].
    pub fn from_legacy_epoch(raw: &str, transaction_unix_s: i64) -> Self {
        let trimmed = raw.trim();
        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            "" | "present" | "2013-2026" | "current" | "now" => {
                Self::new(2026.0, transaction_unix_s, ScenarioBranch::EmpiricalBaseline)
            }
            "nearfuture" | "near_future" | "near-future" | "2027+" => Self::new(
                2038.0,
                transaction_unix_s,
                ScenarioBranch::CooperativeCommons2050,
            ),
            "pre-2013" | "pre2013" | "pre_2013" => {
                Self::new(1996.0, transaction_unix_s, ScenarioBranch::EmpiricalBaseline)
            }
            "palaeo" | "pre-1788" | "pre1788" => {
                Self::new(1788.0, transaction_unix_s, ScenarioBranch::EmpiricalBaseline)
            }
            "pastoral" => Self::new(1855.0, transaction_unix_s, ScenarioBranch::EmpiricalBaseline),
            "recent" | "1980s" => {
                Self::new(1984.0, transaction_unix_s, ScenarioBranch::EmpiricalBaseline)
            }
            _ => {
                let cleaned = lower
                    .trim_end_matches('+')
                    .trim_end_matches('s')
                    .trim();
                let parsed = cleaned.parse::<f64>().ok().filter(|v| v.is_finite());
                let mut year = parsed.unwrap_or(2026.0);
                if lower.ends_with('s') && parsed.is_some() && (year % 10.0).abs() < 1.0e-6 {
                    year += 4.0;
                }
                let clamped = year.clamp(1788.0, 2050.0);
                let branch = if clamped > 2026.5 {
                    ScenarioBranch::CooperativeCommons2050
                } else {
                    ScenarioBranch::EmpiricalBaseline
                };
                Self::new(clamped, transaction_unix_s, branch)
            }
        }
    }

    pub const fn with_branch(mut self, branch: ScenarioBranch) -> Self {
        self.scenario_branch = branch;
        self
    }

    /// Approximate International Atomic Time (`TAI`) seconds relative to 1970-01-01T00:00:00 TAI.
    pub fn valid_time_tai_s(&self) -> i64 {
        const SECONDS_PER_TROPICAL_YEAR: f64 = 31_556_925.2;
        const TAI_MINUS_UTC_S: f64 = 37.0;
        (((self.valid_year - 1970.0) * SECONDS_PER_TROPICAL_YEAR) + TAI_MINUS_UTC_S).round() as i64
    }
}
