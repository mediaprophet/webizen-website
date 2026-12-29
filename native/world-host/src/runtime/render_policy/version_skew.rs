// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Forward/backward SemVer version-skew resolver for render cartridges.

use serde::{Deserialize, Serialize};

/// Canonical `(major, minor, patch)` version tuple.
pub type SemVerTuple = (u16, u16, u16);

/// Concrete deterministic migration step applied when loading an older cartridge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationStep {
    pub rule_id: String,
    pub from_min: SemVerTuple,
    pub to_ver: SemVerTuple,
    pub description: String,
}

/// Deterministic action selected when player and cartridge versions diverge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionSkewAction {
    /// Major and minor versions match; cartridge loads natively with no shim.
    LoadNative,
    /// Cartridge is older than the player; run ordered schema migrations.
    AutoMigrate {
        from: SemVerTuple,
        to: SemVerTuple,
        steps: Vec<MigrationStep>,
    },
    /// Cartridge is newer than the player; never abort load—disable unsupported
    /// extensions and preserve Layer-1 `.10d` static geometry/materials.
    FallbackLayer1StaticTruth {
        reason: String,
        unsupported_features_disabled: Vec<String>,
    },
}

impl VersionSkewAction {
    /// Layer-1 static truth preservation is an invariant across all outcomes.
    #[must_use]
    pub const fn preserves_layer1_truth(&self) -> bool {
        true
    }
}

struct MigrationRule {
    rule_id: &'static str,
    from_min: SemVerTuple,
    to_ver: SemVerTuple,
    description: &'static str,
}

const MIGRATION_RULES: &[MigrationRule] = &[
    MigrationRule {
        rule_id: "mat4_to_mat5",
        from_min: (0, 1, 0),
        to_ver: (1, 0, 0),
        description: "Upgrade legacy MAT4 surface records to MAT5 spectral-layered records",
    },
    MigrationRule {
        rule_id: "v1_emissive_unitless_to_appearance_only",
        from_min: (1, 0, 0),
        to_ver: (1, 1, 0),
        description: "Reclassify unitless v1 emissive scalars as appearance_only hints",
    },
    MigrationRule {
        rule_id: "mat5_to_mat6",
        from_min: (1, 1, 0),
        to_ver: (1, 2, 0),
        description: "Extend MAT5 surface records with MAT6 anisotropy and clearcoat bounds",
    },
    MigrationRule {
        rule_id: "legacy_lut_cap_to_sandbox_33",
        from_min: (1, 2, 0),
        to_ver: (2, 0, 0),
        description: "Clamp legacy look-sheet LUT dimensions to 33^3 sandbox ceiling",
    },
    MigrationRule {
        rule_id: "flat_look_sheet_to_6level_cascade",
        from_min: (2, 0, 0),
        to_ver: (2, 1, 0),
        description: "Wrap flat realm look sheets into Level-4 RealmGlobalLookSheet scope",
    },
];

/// Resolve compatibility between player version and cartridge version without aborting loads.
#[must_use]
pub fn resolve_cartridge_version(
    player_ver: SemVerTuple,
    cartridge_ver: SemVerTuple,
) -> VersionSkewAction {
    if player_ver.0 == cartridge_ver.0 && player_ver.1 == cartridge_ver.1 {
        return VersionSkewAction::LoadNative;
    }

    let is_older = cartridge_ver.0 < player_ver.0
        || (cartridge_ver.0 == player_ver.0 && cartridge_ver.1 < player_ver.1);
    if is_older {
        let mut steps: Vec<MigrationStep> = MIGRATION_RULES
            .iter()
            .filter(|rule| {
                (rule.to_ver.0, rule.to_ver.1) > (cartridge_ver.0, cartridge_ver.1)
                    && (rule.to_ver.0, rule.to_ver.1) <= (player_ver.0, player_ver.1)
            })
            .map(|rule| MigrationStep {
                rule_id: rule.rule_id.to_string(),
                from_min: rule.from_min,
                to_ver: rule.to_ver,
                description: rule.description.to_string(),
            })
            .collect();

        if steps.is_empty() {
            steps.push(MigrationStep {
                rule_id: "minor_compat_bridge".to_string(),
                from_min: cartridge_ver,
                to_ver: player_ver,
                description: format!(
                    "Forward-fill default policy fields from {}.{}.{} to {}.{}.{}",
                    cartridge_ver.0,
                    cartridge_ver.1,
                    cartridge_ver.2,
                    player_ver.0,
                    player_ver.1,
                    player_ver.2
                ),
            });
        }

        return VersionSkewAction::AutoMigrate {
            from: cartridge_ver,
            to: player_ver,
            steps,
        };
    }

    let (reason, unsupported_features_disabled) = if cartridge_ver.0 > player_ver.0 {
        (
            format!(
                "Cartridge major version {}.{} exceeds player {}.{}: falling back to Layer-1 static truth",
                cartridge_ver.0, cartridge_ver.1, player_ver.0, player_ver.1
            ),
            vec![
                "custom_graph_programs".to_string(),
                "future_material_extensions".to_string(),
                "post_optics_overrides".to_string(),
                "zone_weather_scripts".to_string(),
                "realm_look_sheet_v_next".to_string(),
            ],
        )
    } else {
        (
            format!(
                "Cartridge minor version {}.{} exceeds player {}.{}: disabling unknown extensions on Layer-1 base",
                cartridge_ver.0, cartridge_ver.1, player_ver.0, player_ver.1
            ),
            vec![
                "future_material_extensions".to_string(),
                "post_optics_overrides".to_string(),
                "zone_weather_scripts".to_string(),
            ],
        )
    };

    VersionSkewAction::FallbackLayer1StaticTruth {
        reason,
        unsupported_features_disabled,
    }
}
