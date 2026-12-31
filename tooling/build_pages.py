# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""Assemble the static GitHub Pages bundle (_site) from checked-in website roots.

Matches the path routing of tooling/world_server.py and tooling/aaa_review_server.py:
- /             -> site/*
- /publication/ -> publication/generated/*
- /data/        -> data/*
- /recipes/     -> recipes/*
- /schemas/     -> schemas/*
- /packages/    -> packages/* (when present)

Leaves all binary, JSON, Vibe, Q42, 10D, and WASM files byte-for-byte untouched so
runtime SHA-256 verification in native/world-host and copy_aaa_review.py passes.
Adds subpath resolution in generated HTML/JS so the bundle works both at a root
domain (e.g. webizen.au or localhost) and under the GitHub Pages project subpath
(/webizen-website/).
"""
from pathlib import Path
import hashlib
import json
import os
import posixpath
import re
import shutil
import sys

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "_site"
# Cloudflare Workers static assets reject files over 25 MiB.
MAX_ASSET_BYTES = 25 * 1024 * 1024

MOUNT_DIRS = [
    ("data", "data"),
    ("recipes", "recipes"),
    ("schemas", "schemas"),
    ("packages", "packages"),
]
if os.environ.get("WEBIZEN_INCLUDE_DEV_MOUNTS") == "1":
    MOUNT_DIRS.extend([
        ("evidence", "evidence"),
        ("plans", "plans"),
        ("migration", "migration"),
    ])

HEADERS = """\
/*
  X-Content-Type-Options: nosniff
  Cross-Origin-Opener-Policy: same-origin
  Cross-Origin-Embedder-Policy: require-corp
  Cross-Origin-Resource-Policy: same-origin

/
  Cache-Control: public, max-age=0, must-revalidate

/*/
  Cache-Control: public, max-age=0, must-revalidate

/*.html
  Cache-Control: public, max-age=0, must-revalidate

/p/*
  Cross-Origin-Resource-Policy: cross-origin
  Cache-Control: public, max-age=0, must-revalidate

/pkg/native-world/runtime-identity.q42.yaml
  Content-Type: application/yaml-ld-q42; charset=utf-8
  Cache-Control: public, max-age=0, must-revalidate

/pkg/native-world/*.js
  Cache-Control: public, max-age=0, must-revalidate

/pkg/native-world/*.wasm
  Content-Type: application/wasm
  Cache-Control: public, max-age=0, must-revalidate

/*.10d
  Content-Type: application/octet-stream
  Accept-Ranges: bytes
  Cache-Control: public, max-age=31536000, immutable

/*.q42
  Content-Type: application/octet-stream
  Accept-Ranges: bytes
  Cache-Control: public, max-age=0, must-revalidate

/*.hmc
  Content-Type: application/octet-stream
  Accept-Ranges: bytes
  Cache-Control: public, max-age=31536000, immutable

/*.m64
  Content-Type: application/octet-stream
  Accept-Ranges: bytes
  Cache-Control: public, max-age=31536000, immutable

/*.qac
  Content-Type: application/octet-stream
  Accept-Ranges: bytes
  Cache-Control: public, max-age=31536000, immutable

/*.ktx2
  Content-Type: application/octet-stream
  Accept-Ranges: bytes
  Cache-Control: public, max-age=31536000, immutable

/*.f32
  Content-Type: application/octet-stream
  Accept-Ranges: bytes
  Cache-Control: public, max-age=31536000, immutable

/*.vibe
  Content-Type: text/plain; charset=utf-8
  Cache-Control: public, max-age=0, must-revalidate

/*.q42.yaml
  Content-Type: application/yaml-ld-q42; charset=utf-8
  Cache-Control: public, max-age=0, must-revalidate

/*.cborld
  Content-Type: application/cbor
  Cache-Control: public, max-age=0, must-revalidate

/*.n3
  Content-Type: text/n3; charset=utf-8
  Cache-Control: public, max-age=0, must-revalidate

/*.pmtiles
  Content-Type: application/octet-stream
  Accept-Ranges: bytes
  Cross-Origin-Resource-Policy: cross-origin
  Access-Control-Allow-Origin: *
  Access-Control-Expose-Headers: Content-Range, Content-Length, Accept-Ranges, ETag
  Cache-Control: public, max-age=31536000, immutable

/packages/*
  Accept-Ranges: bytes
  Cross-Origin-Resource-Policy: cross-origin
  Access-Control-Allow-Origin: *

/intenteco/*
  Accept-Ranges: bytes
  Cross-Origin-Resource-Policy: cross-origin
  Access-Control-Allow-Origin: *
  Access-Control-Expose-Headers: Content-Range, Content-Length, Accept-Ranges, ETag

/poiesis/*
  Accept-Ranges: bytes
  Cross-Origin-Resource-Policy: cross-origin
  Access-Control-Allow-Origin: *
  Access-Control-Expose-Headers: Content-Range, Content-Length, Accept-Ranges, ETag

/humancentrichealth/*
  Accept-Ranges: bytes
  Cross-Origin-Resource-Policy: cross-origin
  Access-Control-Allow-Origin: *
  Access-Control-Expose-Headers: Content-Range, Content-Length, Accept-Ranges, ETag

/assets.webizen.au/*
  Accept-Ranges: bytes
  Cross-Origin-Resource-Policy: cross-origin
  Access-Control-Allow-Origin: *
  Access-Control-Expose-Headers: Content-Range, Content-Length, Accept-Ranges, ETag

/realms/*
  Accept-Ranges: bytes

/manifolds/*
  Accept-Ranges: bytes

/data/ewm/*
  Accept-Ranges: bytes
"""

QUALIADB_DOCS_URL = "https://mediaprophet.github.io/qualiaDB/"
ALLOWED_RUNTIME_JS = frozenset({
    "webizen_world.js",
    "webizen_gis.js",
    "webizen_worker.js",
    "wasm-chunk-pins.js",
    "asset-worker.js",
    "audio-worklet.js",
    "wasm-chunks.js",
})


def ignore_filter(directory: str, contents: list[str]) -> set[str]:
    ignored = set()
    rel_dir = Path(directory).resolve().relative_to(ROOT).as_posix()
    in_wasm_snippets = (
        rel_dir == "site/pkg/native-world/snippets"
        or rel_dir.startswith("site/pkg/native-world/snippets/")
    )
    for name in contents:
        if name in ("__pycache__", ".git", ".preview", "runs") or name.startswith("rustc"):
            ignored.add(name)
            continue
        if name.endswith((".pyc", ".py", ".sh", ".ps1", ".bat", ".exe", ".pdb", ".o")):
            ignored.add(name)
            continue
        if name.endswith((".js", ".mjs")) and not in_wasm_snippets and name not in ALLOWED_RUNTIME_JS:
            ignored.add(name)
            continue
        if rel_dir == "evidence" and name == "prior-local-files":
            ignored.add(name)
            continue
        if rel_dir == "site/pkg/native-world" and name == "qualified":
            ignored.add(name)
            continue
        if ("/artifacts" in f"/{rel_dir}") and name.endswith((".hmc", ".dxf", ".10d", ".html")):
            ignored.add(name)
            continue
    return ignored


def rel_url(from_dir_posix: str, target_root_path: str) -> str:
    """Convert a root-relative URL like '/world/native.css' or '/?chapter=x#y' to a relative URL."""
    if target_root_path.startswith("/source/"):
        return QUALIADB_DOCS_URL + target_root_path[len("/source/"):]
    # Split query/hash
    match = re.match(r"^([^?#]*)(.*)$", target_root_path)
    path_part, suffix = match.group(1), match.group(2)
    trailing_slash = path_part.endswith("/")
    clean_target = path_part.lstrip("/")
    from_clean = from_dir_posix.strip("/") or "."
    target_clean = clean_target.rstrip("/") or "."
    rel = posixpath.relpath(target_clean, from_clean)
    if rel == ".":
        result = "./"
    else:
        if not rel.startswith("."):
            rel = "./" + rel
        if trailing_slash and not rel.endswith("/"):
            rel += "/"
        result = rel
    if suffix and result == "./":
        return "./" + suffix
    return result + suffix


def _wasm_cache_bust_versions() -> dict[str, str]:
    versions: dict[str, str] = {}
    identity_path = ROOT / "site" / "pkg" / "native-world" / "runtime-identity.q42.yaml"
    if identity_path.is_file():
        id_text = identity_path.read_text(encoding="utf-8")
        m_sha = re.search(
            r'(?m)^wasm:\s*\n(?:[ \t]+[^\n]*\n)*?[ \t]+sha256:\s*["\']?([0-9a-fA-F]{12,64})["\']?',
            id_text,
        )
        if m_sha:
            core_short = m_sha.group(1)[:12]
            versions["/pkg/native-world/webizen_world.js"] = core_short
            versions["/pkg/native-world/webizen_world_bg.wasm"] = core_short
        for chunk_key, stem in (("core", "webizen_world"), ("gis", "webizen_gis"), ("worker", "webizen_worker")):
            m_block = re.search(
                rf'(?m)^  {chunk_key}:\s*\n((?:    [^\n]*\n)+)',
                id_text,
            )
            if not m_block:
                continue
            block = m_block.group(1)
            m_w = re.search(r'(?m)^    sha256:\s*["\']?([0-9a-fA-F]{12,64})["\']?', block)
            m_j = re.search(r'(?m)^    js_sha256:\s*["\']?([0-9a-fA-F]{12,64})["\']?', block)
            if m_w:
                versions[f"/pkg/native-world/{stem}_bg.wasm"] = m_w.group(1)[:12]
            if m_j:
                versions[f"/pkg/native-world/{stem}.js"] = m_j.group(1)[:12]
            elif m_w:
                versions[f"/pkg/native-world/{stem}.js"] = m_w.group(1)[:12]
    chunks_js = ROOT / "site" / "world" / "wasm-chunks.js"
    if chunks_js.is_file():
        versions["/world/wasm-chunks.js"] = hashlib.sha256(chunks_js.read_bytes()).hexdigest()[:12]
    pins_js = ROOT / "site" / "pkg" / "native-world" / "wasm-chunk-pins.js"
    if pins_js.is_file():
        versions["/pkg/native-world/wasm-chunk-pins.js"] = hashlib.sha256(pins_js.read_bytes()).hexdigest()[:12]
    return versions


def rewrite_html(html_path: Path) -> None:
    rel_dir = html_path.parent.relative_to(OUT).as_posix()
    orig_text = html_path.read_text(encoding="utf-8")
    text = orig_text
    versions = _wasm_cache_bust_versions()
    wasm_short = versions.get("/pkg/native-world/webizen_world_bg.wasm", "")

    def replace_attr(m: re.Match) -> str:
        attr, quote, val = m.group(1), m.group(2), m.group(3)
        if val.startswith("//"):
            return m.group(0)
        target = f"{val}?v={versions[val]}" if val in versions else val
        return f"{attr}={quote}{rel_url(rel_dir, target)}{quote}"

    text = re.sub(r'\b(href|src)=(["\'])(/[^"\']*)\2', replace_attr, text)

    def replace_import(m: re.Match) -> str:
        prefix, quote, val = m.group(1), m.group(2), m.group(3)
        if val.startswith("//"):
            return m.group(0)
        target = f"{val}?v={versions[val]}" if val in versions else val
        return f"{prefix}{quote}{rel_url(rel_dir, target)}{quote}"

    text = re.sub(r'(\bfrom\s+)(["\'])(/[^"\']+)\2', replace_import, text)
    text = re.sub(r'(\binit\s*\(\s*)(["\'])(/pkg/[^"\']+)\2', replace_import, text)
    text = re.sub(r'(\bmodule_or_path\s*:\s*)(["\'])(/pkg/[^"\']+)\2', replace_import, text)
    if wasm_short and "/pkg/native-world/webizen_world.js" in orig_text:
        wasm_rel = rel_url(rel_dir, f"/pkg/native-world/webizen_world_bg.wasm?v={wasm_short}")
        text = re.sub(
            r'\bawait\s+init\(\s*\)',
            f"await init({{ module_or_path: '{wasm_rel}' }})",
            text,
        )
    html_path.write_text(text, encoding="utf-8")


def rewrite_js_imports(js_path: Path) -> None:
    rel_dir = js_path.parent.relative_to(OUT).as_posix()
    text = js_path.read_text(encoding="utf-8")
    versions = _wasm_cache_bust_versions()

    def replace_import(m: re.Match) -> str:
        prefix, quote, val = m.group(1), m.group(2), m.group(3)
        if val.startswith("//"):
            return m.group(0)
        target = f"{val}?v={versions[val]}" if val in versions else val
        return f"{prefix}{quote}{rel_url(rel_dir, target)}{quote}"

    updated = re.sub(r'(\bfrom\s+)(["\'])(/[^"\']+)\2', replace_import, text)
    updated = re.sub(
        r'(\bfrom\s+)(["\'])(\.\/wasm-chunks\.js)\2',
        lambda m: (
            f"{m.group(1)}{m.group(2)}./wasm-chunks.js?v={versions['/world/wasm-chunks.js']}{m.group(2)}"
            if "/world/wasm-chunks.js" in versions
            else m.group(0)
        ),
        updated,
    )
    updated = re.sub(
        r'(\bfrom\s+)(["\'])(\.\.\/pkg\/native-world\/wasm-chunk-pins\.js)\2',
        lambda m: (
            f"{m.group(1)}{m.group(2)}../pkg/native-world/wasm-chunk-pins.js?v={versions['/pkg/native-world/wasm-chunk-pins.js']}{m.group(2)}"
            if "/pkg/native-world/wasm-chunk-pins.js" in versions
            else m.group(0)
        ),
        updated,
    )
    updated = re.sub(
        r'(\bfetch\s*\(\s*)(["\'])(/source/[^"\']+)\2',
        lambda m: f"{m.group(1)}{m.group(2)}{QUALIADB_DOCS_URL}{m.group(3)[len('/source/'):]}{m.group(2)}",
        updated,
    )
    if updated != text:
        js_path.write_text(updated, encoding="utf-8")


def write_world_q42_alias(generated: Path, publication_out: Path) -> Path:
    """Write publication/world.q42 as a byte copy of the volume named by current.json.

    The content-addressed volume is tracked. The well-known alias is not, so a
    checkout that Cloudflare builds does not contain it unless this step runs.
    """
    pointer_path = generated / "current.json"
    pointer = json.loads(pointer_path.read_text(encoding="utf-8"))
    name = pointer.get("q42")
    if (
        not isinstance(name, str)
        or not name
        or name != Path(name).name
        or "/" in name
        or "\\" in name
    ):
        raise SystemExit(f"publication current.json names no local q42 volume: {name!r}")
    named = generated / name
    if not named.is_file():
        raise SystemExit(f"Missing publication volume named by current.json: {named}")
    data = named.read_bytes()
    expect = pointer.get("sha256")
    if isinstance(expect, str) and expect:
        digest = hashlib.sha256(data).hexdigest()
        if digest != expect:
            raise SystemExit(
                f"Publication volume {name} sha256 {digest} does not match current.json {expect}"
            )
    publication_out.mkdir(parents=True, exist_ok=True)
    alias = publication_out / "world.q42"
    alias.write_bytes(data)
    return alias


def main() -> int:
    if OUT.exists():
        shutil.rmtree(OUT)
    shutil.copytree(ROOT / "site", OUT, ignore=ignore_filter)
    bg_gitignore = OUT / "pkg" / "native-world" / ".gitignore"
    if bg_gitignore.exists():
        bg_gitignore.unlink()

    shutil.copytree(
        ROOT / "publication" / "generated",
        OUT / "publication",
        dirs_exist_ok=True,
        ignore=ignore_filter,
    )
    write_world_q42_alias(ROOT / "publication" / "generated", OUT / "publication")
    for src_name, dst_name in MOUNT_DIRS:
        src_dir = ROOT / src_name
        if src_dir.exists():
            shutil.copytree(
                src_dir,
                OUT / dst_name,
                dirs_exist_ok=True,
                ignore=ignore_filter,
            )

    (OUT / ".nojekyll").write_text("", encoding="utf-8")
    (OUT / "_headers").write_text(HEADERS, encoding="utf-8")
    (OUT / "404.html").write_text(
        "<!doctype html><title>Not found</title><p>This path is not published on webizen.au.</p>\n",
        encoding="utf-8",
    )

    oversized = []
    for path in OUT.rglob("*"):
        if path.is_file() and path.stat().st_size >= MAX_ASSET_BYTES:
            oversized.append((path.stat().st_size, path.relative_to(OUT).as_posix()))
    if oversized:
        for size, rel in sorted(oversized, reverse=True):
            print(
                f"ERROR: static asset reaches/exceeds Cloudflare Pages 25 MiB limit ({size / (1024 * 1024):.2f} MiB): {rel}. "
                f"Route >= 25 MiB payloads to decentralised federated mirrors (`env.MIRROR_ORIGINS`) via worker/src/index.mjs (https://assets.webizen.au/) "
                f"with HTTP 206 Partial Content + CORP: cross-origin instead of bundling in _site/.",
                file=sys.stderr,
            )
        return 1

    for html_file in OUT.rglob("*.html"):
        rewrite_html(html_file)

    for js_file in (OUT / "lab").rglob("*.js"):
        rewrite_js_imports(js_file)
    for world_js_name in ("asset-worker.js", "wasm-chunks.js"):
        wjs = OUT / "world" / world_js_name
        if wjs.is_file():
            rewrite_js_imports(wjs)

    total_files = sum(1 for _ in OUT.rglob("*") if _.is_file())
    total_bytes = sum(f.stat().st_size for f in OUT.rglob("*") if f.is_file())
    print(f"Built _site: {total_files} files, {total_bytes / (1024 * 1024):.2f} MiB")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
