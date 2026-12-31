# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""Content, rigging, KTX2, derivative, VibeScript, custodianship & review checks for verify_corpus_hmc."""
from __future__ import annotations

import hashlib
import json
import re
import struct
from pathlib import Path
from typing import Any, Callable

REQUIRED_NAMESPACE = "https://ns.civics.au/"
LEGACY_NAMESPACES = (
    "https://qualiadb.org/",
    "http://qualiadb.org/",
    "https://ecopunk.org/",
    "http://ecopunk.org/",
    "https://webcivics.github.io/",
    "http://webcivics.github.io/",
)
PROHIBITED_VOCAB_RE = re.compile(r"\b(?:self-)?" + "sov" + r"ereign\w*\b", re.I)
WIN_DRIVE_RE = re.compile(
    r"(?<![A-Za-z])(?:[A-Za-z]:[/\\]Users[/\\]|[A-Za-z]:[/\\]Program Files|[A-Za-z]:[/\\]github[/\\]|[A-Za-z]:[/\\]synth-output)"
)

STATIC_ARCHITECTURE_TOKENS = frozenset(
    {
        "building",
        "house",
        "library",
        "parliament",
        "quadrangle",
        "hall",
        "pavilion",
        "shelter",
        "sculpture",
        "monument",
        "memorial",
        "obelisk",
        "statue",
        "plaza",
        "bench",
        "table",
        "chair",
        "furniture",
        "sign",
        "noticeboard",
        "fence",
        "rail",
        "shed",
        "barn",
        "block",
        "stall",
        "bay",
        "stand",
        "tower",
        "carillon",
        "pier",
        "pontoon",
        "bridge",
        "footbridge",
        "slab",
        "hut",
        "cottage",
        "gaol",
        "museum",
        "gallery",
        "theatre",
        "stadium",
        "arena",
        "terminal",
        "station",
        "observatory",
        "dome",
        "arch",
        "kit",
        "pole",
        "lamp",
        "bollard",
        "kiosk",
        "fountain",
        "tank",
        "wall",
        "gate",
        "post",
        "marker",
        "exhibit",
        "podium",
        "skid",
        "platform",
        "ramp",
        "dock",
        "jetty",
        "wharf",
        "precinct",
        "campus",
        "centre",
        "center",
        "hub",
        "workshop",
        "concourse",
        "terrace",
        "arbour",
        "auditorium",
        "embassy",
        "esplanade",
        "campground",
        "showground",
        "bakery",
        "store",
        "office",
        "databox",
        "standpipe",
        "switchgear",
        "battery",
        "mast",
        "canopy",
        "bed",
        "plot",
        "pool",
        "wetland",
        "farm",
        "garden",
        "tent",
        "emblem",
        "roadhouse",
        "celestial",
        "magnetosphere",
        "heliospheric",
    }
)

ARTICULATED_EXCLUDED_TOKENS = frozenset(
    {
        "soundscape",
        "soundscapes",
        "estuary",
        "lagoon",
        "swell",
        "surf",
        "ocean",
        "river",
        "terrain",
        "catchment",
        "atmosphere",
        "magnetosphere",
        "heliospheric",
        "celestial",
        "substrate",
        "corridor",
        "road",
        "roads",
        "foliage",
        "assemblage",
    }
)

FLORA_OR_FUNGI_TOKENS = frozenset(
    {
        "acacia",
        "angophora",
        "anigozanthos",
        "araucaria",
        "archontophoenix",
        "atriplex",
        "banksia",
        "brachychiton",
        "bursaria",
        "casuarina",
        "chrysocephalum",
        "citrus",
        "corymbia",
        "daucus",
        "dicksonia",
        "doryanthes",
        "eucalyptus",
        "ficus",
        "jatropha",
        "licuala",
        "lomandra",
        "malus",
        "melaleuca",
        "millettia",
        "mycena",
        "nothofagus",
        "nuytsia",
        "omphalotus",
        "pandanus",
        "poa",
        "pterostylis",
        "rhizophora",
        "swainsona",
        "telopea",
        "themeda",
        "wahlenbergia",
        "flora",
        "foliage",
        "sunflower",
        "tomato",
        "camelina",
        "reed",
    }
)

HUMANOID_TOKENS = frozenset(
    {
        "homo",
        "sapiens",
        "human",
        "explorer",
        "settler",
        "guide",
        "soldier",
        "police",
        "woman",
        "man",
        "lhotsky",
        "macfarlane",
        "ngarigu",
        "buddy",
    }
)

SPACECRAFT_OR_VEHICLE_TOKENS = frozenset(
    {
        "orbital",
        "cubesat",
        "sat",
        "rocket",
        "debris",
        "habitat",
        "starlink",
        "taxi",
        "starman",
        "roadster",
        "volvo",
        "subaru",
        "audi",
        "peugeot",
        "passat",
        "rover",
        "camper",
        "campervan",
        "car",
        "wagon",
        "tram",
        "trailer",
        "barque",
        "rowboat",
        "cart",
    }
)

_APPROVED_STATUS_VALUES = frozenset(
    {
        "approved",
        "human_approved",
        "accepted",
        "signed_off",
        "verified_by_human",
        "complete",
    }
)
_HEX_RE = re.compile(r"^[0-9a-fA-F]+$")
_HEX64_RE = re.compile(r"^[0-9a-fA-F]{64}$")
_ALLOWED_SIG_ALGORITHMS = frozenset(
    {
        "qecp",
        "qecp-v1",
        "ed25519",
        "ml-dsa-65",
        "ml-dsa-87",
        "ed25519+ml-dsa-87",
        "ml-dsa-87+ed25519",
        "qecp-ed25519+ml-dsa-87",
        "qecp-ed25519-ml-dsa-87",
    }
)
_CAPABILITY_INVOKE_CALL_RE = re.compile(r"\bcapability\.invoke\s*\(")
_REVIEW_SKIP_DIRS = frozenset({".git", "__pycache__", "node_modules"})

_CRC32C_FALLBACK_TABLE: list[int] = []
for _idx in range(256):
    _c = _idx
    for _ in range(8):
        _c = (_c >> 1) ^ 0x82F63B78 if (_c & 1) else (_c >> 1)
    _CRC32C_FALLBACK_TABLE.append(_c)


def _crc32c_default(data: bytes | memoryview) -> int:
    crc = 0xFFFFFFFF
    table = _CRC32C_FALLBACK_TABLE
    for b in data:
        crc = table[(crc ^ b) & 0xFF] ^ (crc >> 8)
    return crc ^ 0xFFFFFFFF


def _zeroed_header_crc32c(data: bytes, zero_offset: int, crc32c_fn: Callable[[bytes | memoryview], int]) -> int:
    patched = bytearray(data)
    patched[zero_offset : zero_offset + 4] = b"\x00\x00\x00\x00"
    return crc32c_fn(memoryview(patched))


def _strip_comments_preserve_strings(text: str) -> str:
    """Strip // and /* */ comments while preserving string literals (including https:// URLs)."""
    out: list[str] = []
    i = 0
    n = len(text)
    in_quote: str | None = None
    while i < n:
        ch = text[i]
        if in_quote is not None:
            out.append(ch)
            if ch == "\\" and i + 1 < n:
                out.append(text[i + 1])
                i += 2
                continue
            if ch == in_quote:
                in_quote = None
            i += 1
            continue
        if ch in ('"', "'"):
            in_quote = ch
            out.append(ch)
            i += 1
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "/":
            i += 2
            while i < n and text[i] != "\n":
                i += 1
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "*":
            i += 2
            while i + 1 < n and not (text[i] == "*" and text[i + 1] == "/"):
                if text[i] == "\n":
                    out.append("\n")
                i += 1
            i += 2
            continue
        out.append(ch)
        i += 1
    return "".join(out)


def _mask_string_literals(text: str) -> str:
    """Replace string literal bodies with spaces so identifiers inside strings cannot spoof calls."""
    out: list[str] = []
    i = 0
    n = len(text)
    in_quote: str | None = None
    while i < n:
        ch = text[i]
        if in_quote is not None:
            if ch == "\\" and i + 1 < n:
                out.append("  ")
                i += 2
                continue
            if ch == in_quote:
                in_quote = None
                out.append(ch)
            else:
                out.append("\n" if ch == "\n" else " ")
            i += 1
            continue
        if ch in ('"', "'"):
            in_quote = ch
            out.append(ch)
            i += 1
            continue
        out.append(ch)
        i += 1
    return "".join(out)

_FLORA_BOILERPLATE_PATTERNS = (
    re.compile(r"\bPROSPECT-D\b", re.I),
    re.compile(r"\bfoliar_reflectance\b", re.I),
    re.compile(r"\bleaf_trait", re.I),
    re.compile(r"\(biosphere\s*/\s*flora\)", re.I),
    re.compile(r'asset_class\s*:\s*"flora"', re.I),
    re.compile(r"\bchlorophyll_content\b", re.I),
)


def _sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        while True:
            chunk = fh.read(1024 * 1024)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()


def _tokens(text: str) -> set[str]:
    return set(re.findall(r"[a-z0-9]+", text.lower().replace("_", "-")))


def infer_is_celestial(hint: str) -> bool:
    lower = hint.lower().replace("_", "-")
    return (
        lower.startswith("celestial-")
        or "celestial-" in lower
        or "earth-magnetosphere" in lower
        or "heliospheric-" in lower
    )


def infer_is_static_rigid_asset(hint: str) -> bool:
    """True for static architecture, sculptures, monuments, furniture, pavilions, stations, kits, and celestial bodies."""
    if infer_is_celestial(hint):
        return True
    toks = _tokens(hint)
    if (toks & {"camper", "campervan", "trailer", "wagon", "car", "cabriolet", "tram", "vehicle", "taxi", "ferry", "narrowboat"}) and not (
        toks & {"platform", "kit", "exhibit", "depot", "workshop"}
    ):
        return False
    if toks & {"kit", "cart", "watch"}:
        return True
    if toks & HUMANOID_TOKENS:
        return False
    if toks & STATIC_ARCHITECTURE_TOKENS:
        return True
    return False


def infer_is_flora_or_fungi(org: str, slug: str) -> bool:
    if org != "intenteco":
        toks = _tokens(slug)
        return bool(toks & {"sunflower", "tomato", "camelina", "reed"})
    return bool(_tokens(slug) & FLORA_OR_FUNGI_TOKENS)


def requires_articulated_animation(org: str, slug: str, *, is_static_geo: bool) -> bool:
    """True for articulated fauna & humanoids requiring >= 2 clips and >= 2 keyframes."""
    if is_static_geo or infer_is_celestial(slug) or infer_is_static_rigid_asset(slug):
        return False
    toks = _tokens(slug)
    if toks & ARTICULATED_EXCLUDED_TOKENS:
        return False
    if toks & {"kit", "cart", "watch", "exhibit"}:
        return False
    if toks & HUMANOID_TOKENS:
        return True
    if org == "intenteco":
        # Non-flora, non-geomorphic, non-celestial eco-intent species are fauna.
        if toks & FLORA_OR_FUNGI_TOKENS:
            return False
        if toks & {"terrain", "river", "riparian", "woodland", "tile", "tiles", "light", "field"}:
            return False
        return True
    return False


def inspect_skeletal_section_header(
    sec_bytes: bytes,
    crc32c_fn: Callable[[bytes | memoryview], int],
) -> dict[str, Any]:
    """Parse real SKL1 or SKL2 binary headers and verify table lengths + CRC-32C matching qualia-core-db."""
    if len(sec_bytes) < 4:
        return {"magic": "", "valid_header": False, "error": "skeletal_section_too_short"}
    magic = sec_bytes[:4]
    if magic == b"SKL1":
        if len(sec_bytes) < 32:
            return {"magic": "SKL1", "valid_header": False, "error": "skl1_header_too_short"}
        ver, flags = struct.unpack_from("<HH", sec_bytes, 4)
        joints, vertices, clips, tracks, keys, reserved = struct.unpack_from("<6I", sec_bytes, 8)
        expected_len = (
            32
            + joints * 144
            + clips * 32
            + tracks * 8
            + keys * 72
            + vertices * 24
        )
        err = None
        if ver != 1:
            err = f"unsupported_skl1_version:{ver}"
        elif flags != 0 or reserved != 0:
            err = "nonzero_skl1_header_reserved"
        elif len(sec_bytes) != expected_len:
            err = f"skl1_payload_length_mismatch:expected={expected_len},got={len(sec_bytes)}"
        return {
            "magic": "SKL1",
            "version": int(ver),
            "joints": int(joints),
            "vertices": int(vertices),
            "clips": int(clips),
            "tracks": int(tracks),
            "keys": int(keys),
            "expected_len": int(expected_len),
            "valid_header": err is None,
            "error": err,
        }
    if magic == b"SKL2":
        if len(sec_bytes) < 32:
            return {"magic": "SKL2", "valid_header": False, "error": "skl2_header_too_short"}
        ver, flags, joints, loops, landmarks, pathways, ssm_hdrs, ssm_modes = struct.unpack_from(
            "<8H", sec_bytes, 4
        )
        reserved, payload_crc, header_crc = struct.unpack_from("<3I", sec_bytes, 20)
        ver_ok = ver in (1, 2)
        joint_stride = 32 if ver == 1 else 64
        expected_len = (
            32
            + joints * joint_stride
            + loops * 64
            + landmarks * 32
            + pathways * 48
            + ssm_hdrs * 32
            + ssm_modes * 16
        )
        res_ok = reserved == 0
        hdr_crc_ok = crc32c_fn(sec_bytes[:28]) == header_crc
        len_ok = len(sec_bytes) == expected_len
        pay_crc_ok = len_ok and (crc32c_fn(sec_bytes[32:expected_len]) == payload_crc)
        err = None
        if not ver_ok:
            err = f"unsupported_skl2_version:{ver}"
        elif not res_ok:
            err = "nonzero_skl2_reserved"
        elif not hdr_crc_ok:
            err = "invalid_skl2_header_crc32c"
        elif not len_ok:
            err = f"skl2_payload_length_mismatch:expected={expected_len},got={len(sec_bytes)}"
        elif not pay_crc_ok:
            err = "invalid_skl2_payload_crc32c"
        return {
            "magic": "SKL2",
            "version": int(ver),
            "flags": int(flags),
            "joints": int(joints),
            "loop_closures": int(loops),
            "landmarks": int(landmarks),
            "clips": int(ssm_hdrs),
            "tracks": int(pathways),
            "keys": int(ssm_modes),
            "expected_len": int(expected_len),
            "valid_header": err is None,
            "error": err,
        }
    return {"magic": magic.decode("latin-1", "replace"), "valid_header": False, "error": f"unknown_skeletal_magic:{magic!r}"}


def check_ktx2_quality(
    ktx2_info: dict[str, Any],
    *,
    key: str,
    require_compressed: bool,
    is_hero: bool,
) -> list[str]:
    """Validate KTX2 supercompression != 0 and hero primary texture resolution >= 1024x1024."""
    errs: list[str] = []
    supercomp = int(ktx2_info.get("supercompression", 0))
    width = int(ktx2_info.get("width", 0))
    height = int(ktx2_info.get("height", 0))
    if require_compressed and supercomp == 0:
        errs.append(f"ktx2_uncompressed_supercompression_0:{key}")
    if is_hero and (width < 1024 or height < 1024):
        errs.append(f"ktx2_below_hero_resolution_1024:{key}:{width}x{height}")
    return errs


HERO_REPO_SLUGS: frozenset[str] = frozenset(
    {
        # W5-Eco-1 (28 terrain, river, hydrology & celestial repos)
        "alpine-boulder-river",
        "canberra-basin-terrain",
        "celestial-earth",
        "celestial-jupiter",
        "celestial-mars",
        "celestial-moon",
        "celestial-saturn",
        "celestial-sun",
        "celestial-sun-activity",
        "celestial-venus",
        "coral-sea-lagoon-estuary",
        "cotter-bend-river",
        "cotter-bend-terrain",
        "cotter-river-riparian-substrate",
        "earth-magnetosphere",
        "fnq-daintree-coral-terrain",
        "geomorphic-terrain-base-tiles",
        "harbour-tasman-swell",
        "heliospheric-catchment-light-field",
        "lake-burley-griffin-water",
        "northern-rivers-caldera-terrain",
        "nullarbor-bunda-karri-terrain",
        "sandstone-harbour-coast-terrain",
        "seq-noosa-wallum-terrain",
        "snowy-high-country-terrain",
        "southern-ocean-cliff-surf",
        "subtropical-tidal-estuary",
        "wilsons-brunswick-river",
        # W5-Eco-2 (32 hero flora, fauna, colonial & primary species repos)
        "acacia-dealbata",
        "agrotis-infusa",
        "anas-superciliosa",
        "bos-taurus-colonial-1834",
        "bursaria-spinosa",
        "casuarina-cunninghamiana",
        "cyclochila-australasiae",
        "danaus-plexippus",
        "doryanthes-excelsa",
        "endoxyla-cinereus",
        "equus-caballus-colonial-1834",
        "eucalyptus-blakelyi",
        "eucalyptus-camaldulensis",
        "eucalyptus-pulvigera",
        "gymnorhina-tibicen",
        "homo-sapiens",
        "macropus-giganteus",
        "mycena-interrupta",
        "nuytsia-floribunda",
        "omphalotus-nidiformis",
        "opodiphthera-eucalypti",
        "ornithoptera-euphorion",
        "ornithorhynchus-anatinus",
        "papilio-aegeus",
        "papilio-ulysses",
        "psaltoda-plaga",
        "pterostylis-nutans",
        "swainsona-formosa",
        "telopea-speciosissima",
        "thopha-saccata",
        "vanessa-kershawi",
        "wahlenbergia-gloriosa",
        # W5-Poi-1 (26 vehicles, explorers, comms & orbital repos)
        "awd-estate-wagon-1996-white",
        "black-mountain-comms-tower",
        "canberra-metro-lrv-tram",
        "compact-cabriolet-1998-red",
        "crosscountry-estate-wagon-2006-grey",
        "daintree-cable-ferry",
        "electric-canal-narrowboat",
        "eva-orbital-flight-suit",
        "field-studio-explorer-kit",
        "foldout-camp-shelter-trailer",
        "ocs-star-taxi",
        "orbital-comms-sat",
        "orbital-cubesat",
        "orbital-eo-sat",
        "orbital-habitat",
        "orbital-panel-debris",
        "orbital-roadster-exhibit",
        "orbital-rocket-body",
        "orbital-shard-debris",
        "portable-leo-field-terminal",
        "rover-field-utility-4wd",
        "station-wagon-field-car",
        "touring-campervan",
        "touring-estate-wagon-2009-silver",
        "touring-wagon-aero-pod-kit",
        "vintage-windup-camper-1980s",
        # W5-Poi-2 (32 corridors & flagship civic landmarks)
        "canberra-old-parliament-house",
        "canberra-parliament-house",
        "community-grounds-kit",
        "corridor-alpine-snowy-mountains",
        "corridor-barkly-tablelands",
        "corridor-blue-mountains-great-western",
        "corridor-bruce-highway-coastal",
        "corridor-eyre-nullarbor",
        "corridor-gibber-stuart-central",
        "corridor-great-ocean-road",
        "corridor-hume-highway",
        "corridor-kalgoorlie-goldfields",
        "corridor-kimberley-gibbriver",
        "corridor-monaro-snowy-river",
        "corridor-murray-darling-plains",
        "corridor-new-england-tablelands",
        "corridor-pacific-highway-nsw",
        "corridor-pilbara-iron-range",
        "corridor-princess-highway-east",
        "corridor-red-centre-macdonnell",
        "corridor-savannah-way-topend",
        "corridor-south-coast-nsw",
        "corridor-sunraysia-mallee",
        "corridor-tasmania-midland-west",
        "corridor-tropical-wet-tropics",
        "cotter-road-corridor",
        "parliament-house-victoria",
        "state-library-victoria",
        "timber-storage-barn",
        "unimelb-melbourne-connect",
        "unimelb-old-quadrangle",
        "windpump-water-tank-tower",
    }
)


def is_hero_texture_key(key: str) -> bool:
    lk = key.lower()
    if any(skip in lk for skip in ("lut", "brdf", "thumb", "icon", "impostor", "preview")):
        return False
    return (
        any(tok in lk for tok in ("albedo", "basecolor", "base_color", "normal", "orm", "rough", "metallic", "rgba8"))
        or lk.startswith("textures/ktx2/")
    )


def check_derivatives_dir(
    repo_dir: Path,
    crc32c_fn: Callable[[bytes | memoryview], int] | None = None,
) -> tuple[bool, list[str]]:
    """Require dist/derivatives/ containing valid CRC-32C byte-distinct film, game, and cartoon .10d files."""
    crc_fn = crc32c_fn or _crc32c_default
    deriv_dir = repo_dir / "dist" / "derivatives"
    if not deriv_dir.is_dir():
        return False, ["missing_dist_derivatives_dir"]
    files = sorted(p for p in deriv_dir.iterdir() if p.is_file() and p.suffix.lower() == ".10d")
    found: dict[str, Path] = {}
    for role in ("film", "game", "cartoon"):
        matches = [p for p in files if role in p.name.lower()]
        if matches:
            found[role] = matches[0]
    missing = [r for r in ("film", "game", "cartoon") if r not in found]
    if missing:
        return False, [f"missing_derivative_10d:{','.join(missing)}"]
    digests: dict[str, str] = {}
    errs: list[str] = []
    for role, path in found.items():
        raw = path.read_bytes()
        if len(raw) == 0:
            errs.append(f"empty_derivative_10d:{role}")
            continue
        if len(raw) < 64:
            errs.append(f"derivative_10d_too_short:{role}:{len(raw)}")
            continue
        if raw[:4] != b"10d\x00":
            errs.append(f"invalid_derivative_10d_magic:{role}")
            continue
        stored_crc = struct.unpack_from("<I", raw, 52)[0]
        actual_crc = _zeroed_header_crc32c(raw, 52, crc_fn)
        if actual_crc != stored_crc:
            errs.append(f"invalid_derivative_10d_crc32c:{role}")
            continue
        digests[role] = hashlib.sha256(raw).hexdigest()
    if len(digests) == 3 and len(set(digests.values())) < 3:
        errs.append("duplicate_derivative_10d_bytes")
    return len(errs) == 0, errs


def check_non_render_overhead(non_render_ratio: float, *, max_ratio: float = 0.15) -> list[str]:
    if non_render_ratio > max_ratio:
        return [f"non_render_overhead_exceeds_limit:{non_render_ratio:.4f}>{max_ratio:.2f}"]
    return []


def validate_vibe_authenticity(
    vibe_text: str,
    *,
    org: str,
    slug: str,
    rel_label: str,
) -> list[str]:
    """Validate VibeScript namespace, real capability.invoke(...) call, and absence of domain-mismatched boilerplate."""
    errs: list[str] = []
    if not vibe_text.strip():
        return [f"empty_vibe_script:{rel_label}"]
    code_only = _strip_comments_preserve_strings(vibe_text)
    if not code_only.strip():
        return [f"comment_only_vibe_script:{rel_label}"]
    code_no_strings = _mask_string_literals(code_only)
    has_real_ns = REQUIRED_NAMESPACE in code_only
    has_real_invoke = bool(_CAPABILITY_INVOKE_CALL_RE.search(code_no_strings))
    if not has_real_invoke:
        errs.append(f"vibe_missing_capability_invoke_call:{rel_label}")
    if not has_real_ns:
        errs.append(f"vibe_missing_civics_ns:{rel_label}")
    for legacy_ns in LEGACY_NAMESPACES:
        if legacy_ns in vibe_text:
            errs.append(f"vibe_legacy_namespace:{rel_label}:{legacy_ns}")
    if PROHIBITED_VOCAB_RE.search(vibe_text):
        errs.append(f"vibe_prohibited_vocabulary:{rel_label}")
    if WIN_DRIVE_RE.search(vibe_text):
        errs.append(f"vibe_hardcoded_windows_path:{rel_label}")

    is_flora = infer_is_flora_or_fungi(org, slug)
    toks = _tokens(slug)
    is_spacecraft_or_vehicle = bool(toks & SPACECRAFT_OR_VEHICLE_TOKENS)
    is_celestial = infer_is_celestial(slug)

    if not is_flora:
        for pat in _FLORA_BOILERPLATE_PATTERNS:
            if pat.search(vibe_text):
                errs.append(f"vibe_flora_boilerplate_in_non_flora:{rel_label}:{pat.pattern}")
                break

    if "morph_respiratory_or_service" in vibe_text:
        # Reject cloned medical/respiratory stub on made-world, spacecraft, flora/fungi, celestial, or static geomorphic repos.
        if org != "intenteco" or is_flora or is_celestial or is_spacecraft_or_vehicle:
            errs.append(f"vibe_cloned_morph_respiratory_or_service:{rel_label}")

    return errs


def check_manifest_multiscale_layers(
    manifest_doc: dict[str, Any] | None,
    required_layers: tuple[str, ...],
) -> list[str]:
    if not isinstance(manifest_doc, dict):
        return ["missing_multi_scale_layers"]
    raw = manifest_doc.get("multi_scale_layers")
    if not isinstance(raw, (list, tuple)):
        return ["missing_multi_scale_layers"]
    actual = tuple(str(x) for x in raw)
    required = tuple(required_layers)
    present = set(actual)
    missing = [layer for layer in required if layer not in present]
    if missing:
        return [f"incomplete_multi_scale_layers:{','.join(missing)}"]
    if actual != required:
        return [f"out_of_order_multi_scale_layers:{','.join(actual)}"]
    return []


def validate_custodianship_n3(repo_dir: Path) -> tuple[bool, list[str]]:
    cust_path = repo_dir / "source" / "custodianship.n3"
    if not cust_path.is_file():
        return False, ["missing_source_custodianship_n3"]
    try:
        text = cust_path.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        return False, ["custodianship_n3_invalid_utf8"]
    if not text.strip():
        return False, ["empty_source_custodianship_n3"]
    errs: list[str] = []
    if REQUIRED_NAMESPACE not in text:
        errs.append("custodianship_n3_missing_ns_civics_au")
    for legacy_ns in LEGACY_NAMESPACES:
        if legacy_ns in text:
            errs.append(f"custodianship_n3_legacy_namespace:{legacy_ns}")
    if PROHIBITED_VOCAB_RE.search(text):
        errs.append("custodianship_n3_prohibited_vocabulary")
    if WIN_DRIVE_RE.search(text):
        errs.append("custodianship_n3_hardcoded_windows_path")
    return len(errs) == 0, errs


def _is_valid_signature_record(sig_obj: dict[str, Any]) -> bool:
    algo = str(sig_obj.get("algorithm") or "").strip().lower()
    did = str(sig_obj.get("reviewer_did") or "").strip()
    sig_hex = str(sig_obj.get("signature_hex") or "").strip()
    signed_digest = str(sig_obj.get("signed_digest") or "").strip()
    if algo not in _ALLOWED_SIG_ALGORITHMS:
        return False
    if not did.startswith("did:") or len(did) <= 4:
        return False
    if len(sig_hex) < 128 or not _HEX_RE.fullmatch(sig_hex):
        return False
    if not _HEX64_RE.fullmatch(signed_digest):
        return False
    return True


def _has_verifiable_human_signature(obj: dict[str, Any]) -> bool:
    sig_block = obj.get("human_signature")
    if isinstance(sig_block, dict) and _is_valid_signature_record(sig_block):
        return True
    return _is_valid_signature_record(obj)


def _check_review_mapping(obj: Any, label: str, errs: list[str]) -> None:
    if isinstance(obj, dict):
        for field in ("human_review_status", "art_approval"):
            if field in obj:
                val = str(obj.get(field) or "").strip()
                norm = val.lower()
                if norm == "pending_human_review":
                    continue
                if norm in _APPROVED_STATUS_VALUES or "approved" in norm or "accepted" in norm:
                    if not _has_verifiable_human_signature(obj):
                        errs.append(f"unverified_{field}:{label}:{val}")
                else:
                    errs.append(f"invalid_{field}:{label}:{val}")
        for k, v in obj.items():
            if isinstance(v, (dict, list)):
                _check_review_mapping(v, f"{label}.{k}", errs)
    elif isinstance(obj, list):
        for i, item in enumerate(obj):
            if isinstance(item, (dict, list)):
                _check_review_mapping(item, f"{label}[{i}]", errs)


def check_human_review_status(repo_dir: Path, manifest_doc: dict[str, Any] | None) -> list[str]:
    """Fail closed if any manifest or dossier claims human approval without a verifiable QECP/Ed25519 signature."""
    errs: list[str] = []
    if manifest_doc is not None:
        _check_review_mapping(manifest_doc, "manifest.q42.yaml", errs)
    candidate_json: list[Path] = []
    if repo_dir.is_dir():
        for p in sorted(repo_dir.rglob("*.json")):
            if not p.is_file():
                continue
            rel_parts = p.relative_to(repo_dir).parts
            if any(part in _REVIEW_SKIP_DIRS or part.startswith("target") for part in rel_parts[:-1]):
                continue
            lname = p.name.lower()
            if any(tok in lname for tok in ("dossier", "claim-ledger", "claims", "review", "approval")):
                candidate_json.append(p)
    for jp in candidate_json:
        try:
            data = json.loads(jp.read_text(encoding="utf-8"))
        except Exception:
            errs.append(f"invalid_review_json:{jp.relative_to(repo_dir).as_posix()}")
            continue
        _check_review_mapping(data, jp.relative_to(repo_dir).as_posix(), errs)
    return errs
