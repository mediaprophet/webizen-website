//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! `DeviceTier` and `AnatomyXRayMode` `.10d` character asset selection.
//!
//! Verified SHA-256 digests are NOT hardcoded in non-test kinematics code;
//! `world-host` resolves verified SHA-256s at runtime from `webizen-cartridge`'s
//! `cotter-field-study.cartridge.q42.yaml` and passes them via
//! [`CharacterAssetDescriptor::with_cartridge_sha256`] or
//! [`select_character_asset_with_override`].

/// Same-origin asset URLs for `homo-sapiens` LODs and Anatomy X-Ray (`WEB-WP-17`).
pub const HOMO_SAPIENS_LOD0_URL: &str = "/intenteco/homo-sapiens/dist/lods/homo-sapiens-lod0.10d";
pub const HOMO_SAPIENS_LOD1_URL: &str = "/intenteco/homo-sapiens/dist/lods/homo-sapiens-lod1.10d";
pub const HOMO_SAPIENS_LOD2_URL: &str = "/intenteco/homo-sapiens/dist/lods/homo-sapiens-lod2.10d";
pub const HOMO_SAPIENS_ANATOMY_XRAY_URL: &str =
    "/intenteco/homo-sapiens/dist/lods/homo-sapiens-anatomy-xray.10d";

/// `WEB-WP-17` asset descriptor (URL, optional cartridge SHA-256 digest, byte length, triangle count).
///
/// Static descriptors default to `sha256: ""`; `world-host` resolves verified SHA-256 digests
/// from `webizen-cartridge`'s `cotter-field-study.cartridge.q42.yaml`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterAssetDescriptor {
    pub url: &'static str,
    pub sha256: &'static str,
    pub bytes: usize,
    pub triangle_count: u32,
}

impl CharacterAssetDescriptor {
    /// Return a copy of this descriptor populated with a verified SHA-256 digest
    /// resolved from `webizen-cartridge` (`cotter-field-study.cartridge.q42.yaml`).
    pub const fn with_cartridge_sha256(mut self, sha256: &'static str) -> Self {
        self.sha256 = sha256;
        self
    }
}

/// Owned resolved character asset descriptor returned when applying dynamic
/// `webizen-cartridge` SHA-256 overrides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedCharacterAsset {
    pub url: &'static str,
    pub sha256: String,
    pub bytes: usize,
    pub triangle_count: u32,
}

pub const ASSET_LOD0: CharacterAssetDescriptor = CharacterAssetDescriptor {
    url: HOMO_SAPIENS_LOD0_URL,
    sha256: "",
    bytes: 140_800,
    triangle_count: 7_432,
};

pub const ASSET_LOD1: CharacterAssetDescriptor = CharacterAssetDescriptor {
    url: HOMO_SAPIENS_LOD1_URL,
    sha256: "",
    bytes: 91_136,
    triangle_count: 3_616,
};

pub const ASSET_LOD2: CharacterAssetDescriptor = CharacterAssetDescriptor {
    url: HOMO_SAPIENS_LOD2_URL,
    sha256: "",
    bytes: 50_560,
    triangle_count: 1_900,
};

pub const ASSET_ANATOMY_XRAY: CharacterAssetDescriptor = CharacterAssetDescriptor {
    url: HOMO_SAPIENS_ANATOMY_XRAY_URL,
    sha256: "",
    bytes: 133_184,
    triangle_count: 5_088,
};

/// Human character visual surface mode (outer integument vs osteology/myology/viscera X-Ray).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AnatomyXRayMode {
    #[default]
    Integument,
    AnatomyXRay,
}

impl AnatomyXRayMode {
    pub const fn toggle(self) -> Self {
        match self {
            Self::Integument => Self::AnatomyXRay,
            Self::AnatomyXRay => Self::Integument,
        }
    }

    pub const fn is_xray(self) -> bool {
        matches!(self, Self::AnatomyXRay)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Integument => "integument",
            Self::AnatomyXRay => "anatomy-xray",
        }
    }

    pub const fn from_bool(active: bool) -> Self {
        if active {
            Self::AnatomyXRay
        } else {
            Self::Integument
        }
    }
}

/// Device capability tier mirroring `runtime::graphics::DeviceTier` without
/// coupling `character` to browser/WASM modules.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DeviceTier {
    TierA_DesktopWebGPU,
    #[default]
    TierB_DesktopWebGL2_MobileWebGPU,
    TierC_MobileWebGL2,
}

impl DeviceTier {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TierA_DesktopWebGPU => "tier-a",
            Self::TierB_DesktopWebGL2_MobileWebGPU => "tier-b",
            Self::TierC_MobileWebGL2 => "tier-c",
        }
    }

    /// Map `runtime::graphics::DeviceTier::as_str()` (`"tier-a"`, `"tier-b"`, `"tier-c"`).
    pub fn from_tier_id(tier_id: &str) -> Self {
        match tier_id.trim().to_ascii_lowercase().as_str() {
            "tier-a" | "a" | "lod0" => Self::TierA_DesktopWebGPU,
            "tier-c" | "c" | "lod2" => Self::TierC_MobileWebGL2,
            _ => Self::TierB_DesktopWebGL2_MobileWebGPU,
        }
    }
}

/// Select the `homo-sapiens` `.10d` asset descriptor for `(DeviceTier, AnatomyXRayMode)`.
pub const fn select_character_asset(
    tier: DeviceTier,
    mode: AnatomyXRayMode,
) -> CharacterAssetDescriptor {
    match mode {
        AnatomyXRayMode::AnatomyXRay => ASSET_ANATOMY_XRAY,
        AnatomyXRayMode::Integument => match tier {
            DeviceTier::TierA_DesktopWebGPU => ASSET_LOD0,
            DeviceTier::TierB_DesktopWebGL2_MobileWebGPU => ASSET_LOD1,
            DeviceTier::TierC_MobileWebGL2 => ASSET_LOD2,
        },
    }
}

/// Select the `homo-sapiens` `.10d` asset descriptor with a `webizen-cartridge` `(url, sha256)` override map.
pub fn select_character_asset_with_override<'a, I>(
    tier: DeviceTier,
    mode: AnatomyXRayMode,
    overrides: I,
) -> ResolvedCharacterAsset
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    let base = select_character_asset(tier, mode);
    let sha256 = overrides
        .into_iter()
        .find(|(url, _)| *url == base.url)
        .map(|(_, digest)| digest.to_string())
        .unwrap_or_else(|| base.sha256.to_string());
    ResolvedCharacterAsset {
        url: base.url,
        sha256,
        bytes: base.bytes,
        triangle_count: base.triangle_count,
    }
}

/// Select the same-origin `/intenteco/homo-sapiens/dist/lods/...` URL.
pub const fn select_character_asset_url(
    tier: DeviceTier,
    mode: AnatomyXRayMode,
) -> &'static str {
    select_character_asset(tier, mode).url
}

/// Convenience helper for callers holding `runtime::graphics::DeviceTier::as_str()`.
pub fn select_character_asset_url_for_tier_id(
    tier_id: &str,
    mode: AnatomyXRayMode,
) -> &'static str {
    select_character_asset_url(DeviceTier::from_tier_id(tier_id), mode)
}
