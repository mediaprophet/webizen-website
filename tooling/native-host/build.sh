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
    --help|-h)
      echo "Usage: $0 [--output <dir>] [--bindgen <path>] [--local-preview] [--fast-dev] [--skip-if-unchanged]"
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

if [[ "$SKIP_IF_UNCHANGED" -eq 1 && -f "$OUTPUT_DIR/runtime-identity.q42.yaml" && -f "$OUTPUT_DIR/webizen_world_bg.wasm" && -f "$OUTPUT_DIR/webizen_world.js" ]]; then
  if "$PYTHON_BIN" - "$REPO_ROOT" "$OUTPUT_DIR/runtime-identity.q42.yaml" "$CRATE_DIR/Cargo.lock" <<'PY'
import hashlib, pathlib, sys
root = pathlib.Path(sys.argv[1])
identity_text = pathlib.Path(sys.argv[2]).read_text(encoding="utf-8")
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
sys.exit(0 if (fp in identity_text and lock_sha in identity_text) else 1)
PY
  then
    echo "Skipping native-world WASM build: host_source_fingerprint and Cargo.lock unchanged."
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

WASM_OPT_BIN="${WASM_OPT_BIN:-$(PATH="$HOME/.local/bin:$PATH" command -v wasm-opt || true)}"
if [[ "$FAST_DEV" -eq 0 && "${WEBIZEN_ENABLE_WASM_OPT:-0}" == "1" && -n "$WASM_OPT_BIN" && -x "$WASM_OPT_BIN" ]]; then
  WASM_OUT="$OUTPUT_DIR/webizen_world_bg.wasm"
  "$WASM_OPT_BIN" -Oz \
    --enable-simd \
    --enable-bulk-memory \
    --enable-reference-types \
    --enable-mutable-globals \
    --enable-sign-ext \
    --enable-nontrapping-float-to-int \
    --enable-multivalue \
    "$WASM_OUT" -o "$WASM_OUT.opt"
  if command -v brotli >/dev/null 2>&1; then
    PRE_SZ=$(brotli -c -q 11 "$WASM_OUT" | wc -c)
    OPT_SZ=$(brotli -c -q 11 "$WASM_OUT.opt" | wc -c)
  else
    PRE_SZ=$(wc -c < "$WASM_OUT")
    OPT_SZ=$(wc -c < "$WASM_OUT.opt")
  fi
  if [[ "$OPT_SZ" -le "$PRE_SZ" ]]; then
    mv "$WASM_OUT.opt" "$WASM_OUT"
  else
    echo "Keeping pre-wasm-opt WASM (brotli/raw $PRE_SZ <= $OPT_SZ bytes)."
    rm -f "$WASM_OUT.opt"
  fi
fi

RECEIPT_ARGS=(--output "$OUTPUT_DIR" --bindgen "$BINDGEN_BIN")
if [[ "$LOCAL_PREVIEW" -eq 1 ]]; then
  RECEIPT_ARGS+=(--local-preview)
fi
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
"$PYTHON_BIN" "$SCRIPT_DIR/receipt.py" "${RECEIPT_ARGS[@]}"
