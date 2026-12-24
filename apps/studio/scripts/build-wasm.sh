#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
STUDIO_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${STUDIO_DIR}/../.." && pwd)"

TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
OUT_DIR="${STUDIO_DIR}/src/wasm"

if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo not found on PATH" >&2
  exit 1
fi

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  echo "error: wasm-bindgen CLI not found on PATH (install with: cargo install wasm-bindgen-cli)" >&2
  exit 1
fi

echo "[tambour-wasm] Building release wasm32-unknown-unknown binary..."
CARGO_TARGET_DIR="${TARGET_DIR}" \
CARGO_BUILD_JOBS="${BUILD_JOBS}" \
  cargo build --release \
    --manifest-path "${REPO_ROOT}/Cargo.toml" \
    -p tambour-wasm \
    --target wasm32-unknown-unknown

WASM_BIN="${TARGET_DIR}/wasm32-unknown-unknown/release/tambour_wasm.wasm"
if [[ ! -f "${WASM_BIN}" ]]; then
  echo "error: expected WASM artifact not found at ${WASM_BIN}" >&2
  exit 1
fi

rm -rf "${OUT_DIR}"
mkdir -p "${OUT_DIR}"

echo "[tambour-wasm] Running wasm-bindgen --target web -> ${OUT_DIR}..."
wasm-bindgen --target web --out-dir "${OUT_DIR}" "${WASM_BIN}"

OUT_WASM="${OUT_DIR}/tambour_wasm_bg.wasm"
WASM_BYTES="$(wc -c < "${OUT_WASM}")"
WASM_KB="$(( (WASM_BYTES + 1023) / 1024 ))"
echo "[tambour-wasm] Ready: ${OUT_WASM} (${WASM_KB} KiB / ${WASM_BYTES} bytes)"
