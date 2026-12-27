# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""Executable EWM test harness helpers: compiled Rust host tests, live HTTP server, and binary headers.

Zero .rs source-string grepping and zero ad-hoc Python re-implementations of Rust domain logic.
"""
from __future__ import annotations

import contextlib
import re
import struct
import subprocess
import sys
import threading
from http.server import ThreadingHTTPServer
from pathlib import Path
from typing import Iterator

ROOT = Path(__file__).resolve().parents[2]
WORLD_HOST_MANIFEST = ROOT / "native/world-host/Cargo.toml"
TOOLING_DIR = ROOT / "tooling"
if str(TOOLING_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLING_DIR))

_PASSED_RUST_FILTERS: dict[str, str] = {}
_RESULT_RE = re.compile(r"test result:\s+ok\.\s+(\d+)\s+passed;\s+0\s+failed;")


def run_host_rust_test(test_filter: str, *, timeout: int = 180) -> str:
    """Execute a real compiled Rust unit test filter in `native/world-host` and require >= 1 pass."""
    if test_filter in _PASSED_RUST_FILTERS:
        return _PASSED_RUST_FILTERS[test_filter]
    proc = subprocess.run(
        [
            "cargo",
            "test",
            "--manifest-path",
            str(WORLD_HOST_MANIFEST),
            "--lib",
            test_filter,
            "--",
            "--nocapture",
        ],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=timeout,
    )
    combined = f"{proc.stdout}\n{proc.stderr}"
    if proc.returncode != 0:
        raise AssertionError(
            f"Compiled Rust test filter {test_filter!r} failed (exit {proc.returncode}):\n{combined}"
        )
    match = _RESULT_RE.search(combined)
    if not match:
        raise AssertionError(
            f"Missing 'test result: ok.' summary for Rust test filter {test_filter!r}:\n{combined}"
        )
    passed_count = int(match.group(1))
    if passed_count < 1:
        raise AssertionError(
            f"Rust test filter {test_filter!r} matched 0 tests (silent zero-test pass refused):\n{combined}"
        )
    _PASSED_RUST_FILTERS[test_filter] = combined
    return combined


def verify_q42_v4_header(path: Path, *, max_bytes: int = 16 * 1024 * 1024) -> int:
    """Verify binary Q42VOL v4 magic, version=4 header, non-trivial payload, and whole-volume cap."""
    assert path.is_file(), f"Missing Q42 volume: {path}"
    raw = path.read_bytes()
    assert len(raw) >= 64, f"Truncated Q42 volume (<64 B): {path}"
    assert len(raw) <= max_bytes, f"Q42 volume {path} ({len(raw)} B) exceeds cap ({max_bytes} B)"
    assert raw[:4] == b"Q42\x00", f"Invalid Q42 magic in {path}: {raw[:4]!r}"
    version = int.from_bytes(raw[4:6], "little")
    assert version == 4, f"Expected Q42VOL v4 in {path}, got v{version}"
    return len(raw)


def verify_png_ihdr(path: Path) -> tuple[int, int, int]:
    """Read binary PNG magic + IHDR chunk and return (width, height, color_type)."""
    assert path.is_file(), f"Missing PNG file: {path}"
    raw = path.read_bytes()
    assert len(raw) > 32, f"Truncated PNG file: {path}"
    assert raw[:8] == b"\x89PNG\r\n\x1a\n", f"File is not a genuine PNG ({raw[:8]!r}): {path}"
    assert raw[12:16] == b"IHDR", f"Missing PNG IHDR chunk in {path}"
    width, height, _bit_depth, color_type = struct.unpack(">IIBB", raw[16:26])
    assert width > 0 and height > 0, f"Invalid PNG dimensions {width}x{height} in {path}"
    return width, height, color_type


@contextlib.contextmanager
def live_world_server() -> Iterator[str]:
    """Run tooling/world_server.Handler on an ephemeral localhost TCP port."""
    import world_server  # imported lazily from TOOLING_DIR

    server = ThreadingHTTPServer(("127.0.0.1", 0), world_server.Handler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        yield f"http://127.0.0.1:{port}"
    finally:
        server.shutdown()
        server.server_close()
        thread.join(timeout=5)
