"""Helper for reading decomposed Rust modules and extracted domain crates in EWM tests.

Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

EXTRACTED_CRATES: dict[str, Path] = {
    "vehicle": ROOT / "native/crates/webizen-kinematics/src/vehicle",
    "vehicle_camera": ROOT / "native/crates/webizen-kinematics/src/vehicle_camera",
    "character": ROOT / "native/crates/webizen-kinematics/src/character",
    "wildlife_yield": ROOT / "native/crates/webizen-kinematics/src/wildlife_yield",
    "camera_boundary": ROOT / "native/crates/webizen-kinematics/src/camera_boundary",
    "propulsion": ROOT / "native/crates/webizen-kinematics/src/propulsion.rs",
    "plenum_render_governor": ROOT / "native/crates/webizen-plenum/src/plenum_render_governor",
    "plenum_safety": ROOT / "native/crates/webizen-plenum/src/plenum_safety",
    "plenum_world_expansion": ROOT / "native/crates/webizen-plenum/src/plenum_world_expansion",
}


def resolve_module_target(path: Path) -> Path:
    if path.exists():
        return path
    folder = path.with_suffix("")
    if folder.is_dir():
        return folder
    mapped = EXTRACTED_CRATES.get(path.stem)
    if mapped is not None and mapped.exists():
        return mapped
    return path


def module_exists(path: Path) -> bool:
    target = resolve_module_target(path)
    return target.is_file() or (target.is_dir() and any(target.rglob("*.rs")))


def read_rust_module(path: Path, *, include_tests: bool = True) -> str:
    target = resolve_module_target(path)
    if target.is_file():
        return target.read_text(encoding="utf-8")
    if target.is_dir():
        parts: list[str] = []
        # `src/runtime.rs` became `src/runtime/*.rs`; avoid pulling unrelated
        # child modules (e.g. `play/mod.rs` doc comments) into `runtime.rs` checks.
        iterator = (
            target.glob("*.rs")
            if target == ROOT / "native/world-host/src/runtime"
            else target.rglob("*.rs")
        )
        for rs in sorted(iterator):
            if not include_tests and rs.name.startswith("tests"):
                continue
            parts.append(rs.read_text(encoding="utf-8"))
        return "\n".join(parts)
    raise FileNotFoundError(f"Rust module not found: {path}")
