#!/usr/bin/env bash
# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
# Portable Linux/macOS WASM build & runtime-identity receipt wrapper (GATE-06 / ENF-09).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
CRATE_DIR="$REPO_ROOT/native/world-host"
OUTPUT_DIR="$REPO_ROOT/site/pkg/native-world"
BINDGEN_BIN="${WASM_BINDGEN_BIN:-$(command -v wasm-bindgen || true)}"
LOCAL_PREVIEW=0
FAST_DEV=0
SKIP_IF_UNCHANGED=0
RELEASE_GATE=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --output)
      OUTPUT_DIR="$2"
      shift 2
      ;;
    --bindgen)
      BINDGEN_BIN="$2"
      shift 2
      ;;
    --local-preview)
      LOCAL_PREVIEW=1
      shift
      ;;
    --fast-dev)
      FAST_DEV=1
      shift
      ;;
    --skip-if-unchanged)
      SKIP_IF_UNCHANGED=1
      shift
      ;;
    --gate)
      RELEASE_GATE=1
      shift
      ;;
    --help|-h)
      echo "Usage: $0 [--output <dir>] [--bindgen <path>] [--local-preview] [--fast-dev] [--skip-if-unchanged] [--gate]"
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 2
      ;;
  esac
done

mkdir -p "$OUTPUT_DIR"
OUTPUT_DIR="$(cd "$OUTPUT_DIR" && pwd)"

if [[ -z "$BINDGEN_BIN" || ! -x "$BINDGEN_BIN" ]]; then
  echo "ERROR: wasm-bindgen CLI not found; set WASM_BINDGEN_BIN or pass --bindgen <path>" >&2
  exit 1
fi

PYTHON_BIN="$(command -v python3 || command -v python)"

GIS_CHUNK_DIR="$REPO_ROOT/native/crates/world-gis-chunk"
WORKER_CHUNK_DIR="$REPO_ROOT/native/crates/world-worker-chunk"

if [[ "$SKIP_IF_UNCHANGED" -eq 1 \
  && -f "$OUTPUT_DIR/runtime-identity.q42.yaml" \
  && -f "$OUTPUT_DIR/webizen_world_bg.wasm" && -f "$OUTPUT_DIR/webizen_world.js" \
  && -f "$OUTPUT_DIR/webizen_gis_bg.wasm" && -f "$OUTPUT_DIR/webizen_gis.js" \
  && -f "$OUTPUT_DIR/webizen_worker_bg.wasm" && -f "$OUTPUT_DIR/webizen_worker.js" ]]; then
  if "$PYTHON_BIN" - "$REPO_ROOT" "$OUTPUT_DIR" "$CRATE_DIR/Cargo.lock" <<'PY'
import hashlib, pathlib, sys
root = pathlib.Path(sys.argv[1])
out_dir = pathlib.Path(sys.argv[2])
identity_text = (out_dir / "runtime-identity.q42.yaml").read_text(encoding="utf-8")
lock_sha = hashlib.sha256(pathlib.Path(sys.argv[3]).read_bytes()).hexdigest()
native_root = root / "native"
rs_files = sorted(
    (
        p for p in native_root.rglob("*.rs")
        if not any(part.startswith("target") for part in p.relative_to(native_root).parts[:-1])
    ),
    key=lambda p: p.relative_to(root).as_posix(),
)
fp = hashlib.sha256(
    "\n".join(f"{p.relative_to(root).as_posix()}:{hashlib.sha256(p.read_bytes()).hexdigest()}" for p in rs_files).encode()
).hexdigest()
chunk_manifests = [
    rel for rel in (
        "native/crates/world-gis-chunk/Cargo.toml",
        "native/crates/world-gis-chunk/Cargo.lock",
        "native/crates/world-worker-chunk/Cargo.toml",
        "native/crates/world-worker-chunk/Cargo.lock",
    ) if (root / rel).is_file()
]
chunk_fp = hashlib.sha256(
    "\n".join(f"{rel}:{hashlib.sha256((root / rel).read_bytes()).hexdigest()}" for rel in chunk_manifests).encode()
).hexdigest()
served_names = (
    "webizen_world_bg.wasm", "webizen_world.js",
    "webizen_gis_bg.wasm", "webizen_gis.js",
    "webizen_worker_bg.wasm", "webizen_worker.js",
)
served_ok = all(
    hashlib.sha256((out_dir / name).read_bytes()).hexdigest() in identity_text
    for name in served_names
)
ok = (
    fp in identity_text
    and lock_sha in identity_text
    and chunk_fp in identity_text
    and "wasm_chunks:" in identity_text
    and "qecp_signature:" in identity_text
    and served_ok
)
sys.exit(0 if ok else 1)
PY
  then
    echo "Skipping native-world WASM build: source, chunk manifests, Cargo.lock, and all 6 on-disk chunk SHA-256s unchanged."
    exit 0
  fi
fi

TARGET_DIR="${WEBIZEN_WASM_TARGET_DIR:-${CARGO_TARGET_DIR:-$REPO_ROOT/target-production-core-wasm}}"
export CARGO_TARGET_DIR="$TARGET_DIR"
if [[ -n "${WEBIZEN_RUST_TOOLCHAIN:-}" ]]; then
  export RUSTUP_TOOLCHAIN="$WEBIZEN_RUST_TOOLCHAIN"
fi
WORKSPACE_ROOT="$(cd "$REPO_ROOT/.." && pwd)"
export RUSTFLAGS="-C target-feature=+simd128 -C link-arg=-zstack-size=8388608 -C link-arg=--max-memory=1073741824 --cfg getrandom_backend=\"wasm_js\" --remap-path-prefix=$WORKSPACE_ROOT/=@/"

if [[ "$FAST_DEV" -eq 1 ]]; then
  PROFILE_ARGS=(--profile wasm-dev)
  PROFILE_DIR="wasm-dev"
else
  PROFILE_ARGS=(--release)
  PROFILE_DIR="release"
fi

CARGO_LOCK_ARGS=()
if [[ "${WEBIZEN_UNLOCKED_BUILD:-0}" != "1" ]]; then
  CARGO_LOCK_ARGS+=(--locked)
fi
if [[ "${WEBIZEN_OFFLINE_BUILD:-0}" == "1" ]]; then
  CARGO_LOCK_ARGS+=(--offline)
fi

build_chunk() {
  local crate_dir="$1"
  local artifact_stem="$2"
  local out_name="$3"
  local lock_args=()
  if [[ "${WEBIZEN_UNLOCKED_BUILD:-0}" != "1" && -f "$crate_dir/Cargo.lock" ]]; then
    lock_args+=(--locked)
  fi
  if [[ "${WEBIZEN_OFFLINE_BUILD:-0}" == "1" ]]; then
    lock_args+=(--offline)
  fi
  (
    cd "$crate_dir"
    cargo build --lib --target wasm32-unknown-unknown "${PROFILE_ARGS[@]}" "${lock_args[@]}"
  )
  local wasm_artifact="$TARGET_DIR/wasm32-unknown-unknown/$PROFILE_DIR/${artifact_stem}.wasm"
  "$BINDGEN_BIN" "$wasm_artifact" \
    --target web \
    --out-dir "$OUTPUT_DIR" \
    --out-name "$out_name" \
    --remove-name-section \
    --remove-producers-section
}

IS_CI_OR_GATE=0
if [[ "$RELEASE_GATE" -eq 1 || "${CI:-}" == "true" || "${CI:-}" == "1" || "${GITHUB_ACTIONS:-}" == "true" || "${WEBIZEN_RELEASE_GATE:-}" == "1" ]]; then
  IS_CI_OR_GATE=1
fi
if [[ "$IS_CI_OR_GATE" -eq 1 && -z "${WEBIZEN_QECP_SIGNING_SEED:-}" ]]; then
  echo "ERROR: WEBIZEN_QECP_SIGNING_SEED is required on CI/release gates (fail-closed)." >&2
  exit 2
fi
if [[ -n "${WEBIZEN_QECP_SIGNING_SEED:-}" ]]; then
  PIN_ARGS=(--print-pins)
  if [[ "$IS_CI_OR_GATE" -eq 1 ]]; then
    PIN_ARGS+=(--gate)
  fi
  PIN_JSON="$(env -u RUSTFLAGS -u CARGO_ENCODED_RUSTFLAGS -u CARGO_TARGET_DIR \
    cargo run --quiet --manifest-path "$CRATE_DIR/Cargo.toml" --bin sign_runtime_identity -- "${PIN_ARGS[@]}")"
  read -r PIN_ED_HEX PIN_ML_SHA < <("$PYTHON_BIN" -c 'import json,sys; d=json.loads(sys.argv[1]); print(d["ed25519_pubkey_hex"], d["mldsa87_pubkey_sha256"])' "$PIN_JSON")
  export WEBIZEN_TRUSTED_RUNTIME_ED25519_PUBKEY_HEX="$PIN_ED_HEX"
  export WEBIZEN_TRUSTED_RUNTIME_ED25519_PK_HEX="$PIN_ED_HEX"
  export WEBIZEN_TRUSTED_RUNTIME_MLDSA87_PUBKEY_SHA256="$PIN_ML_SHA"
  export WEBIZEN_TRUSTED_RUNTIME_MLDSA87_PK_SHA256="$PIN_ML_SHA"
fi

# 1. Core boot module (`webizen_world_bg.wasm`) — strictly `--lib`
(
  cd "$CRATE_DIR"
  cargo build --lib --target wasm32-unknown-unknown "${PROFILE_ARGS[@]}" "${CARGO_LOCK_ARGS[@]}"
)
WASM_ARTIFACT="$TARGET_DIR/wasm32-unknown-unknown/$PROFILE_DIR/webizen_world_host.wasm"
"$BINDGEN_BIN" "$WASM_ARTIFACT" \
  --target web \
  --out-dir "$OUTPUT_DIR" \
  --out-name webizen_world \
  --remove-name-section \
  --remove-producers-section

# 2. Lazy GIS chunk (`webizen_gis_bg.wasm`)
build_chunk "$GIS_CHUNK_DIR" "world_gis_chunk" "webizen_gis"

# 3. Lazy Worker chunk (`webizen_worker_bg.wasm`)
build_chunk "$WORKER_CHUNK_DIR" "world_worker_chunk" "webizen_worker"

optimize_wasm_if_enabled() {
  local wasm_out="$1"
  "$WASM_OPT_BIN" -Oz \
    --enable-simd \
    --enable-bulk-memory \
    --enable-reference-types \
    --enable-mutable-globals \
    --enable-sign-ext \
    --enable-nontrapping-float-to-int \
    --enable-multivalue \
    "$wasm_out" -o "$wasm_out.opt"
  local pre_sz opt_sz
  if command -v brotli >/dev/null 2>&1; then
    pre_sz=$(brotli -c -q 11 "$wasm_out" | wc -c)
    opt_sz=$(brotli -c -q 11 "$wasm_out.opt" | wc -c)
  else
    pre_sz=$(wc -c < "$wasm_out")
    opt_sz=$(wc -c < "$wasm_out.opt")
  fi
  if [[ "$opt_sz" -le "$pre_sz" ]]; then
    mv "$wasm_out.opt" "$wasm_out"
  else
    echo "Keeping pre-wasm-opt $(basename "$wasm_out") (brotli/raw $pre_sz <= $opt_sz bytes)."
    rm -f "$wasm_out.opt"
  fi
}

WASM_OPT_BIN="${WASM_OPT_BIN:-$(PATH="$HOME/.local/bin:$PATH" command -v wasm-opt || true)}"
if [[ "$FAST_DEV" -eq 0 && "${WEBIZEN_ENABLE_WASM_OPT:-0}" == "1" && -n "$WASM_OPT_BIN" && -x "$WASM_OPT_BIN" ]]; then
  optimize_wasm_if_enabled "$OUTPUT_DIR/webizen_world_bg.wasm"
  optimize_wasm_if_enabled "$OUTPUT_DIR/webizen_gis_bg.wasm"
  optimize_wasm_if_enabled "$OUTPUT_DIR/webizen_worker_bg.wasm"
fi

RECEIPT_ARGS=(--output "$OUTPUT_DIR" --bindgen "$BINDGEN_BIN")
if [[ "$LOCAL_PREVIEW" -eq 1 ]]; then
  RECEIPT_ARGS+=(--local-preview)
fi
if [[ "$IS_CI_OR_GATE" -eq 1 ]]; then
  RECEIPT_ARGS+=(--gate)
fi
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
"$PYTHON_BIN" "$SCRIPT_DIR/receipt.py" "${RECEIPT_ARGS[@]}"
