#!/usr/bin/env bash
# Build complete deployable Tambour Cloudflare Worker static bundle (WASM Studio + 18-piece Showcase Gallery).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "=== [1/4] Building Rust WASM bundle ==="
bash apps/studio/scripts/build-wasm.sh

echo "=== [2/4] Building Atelier Studio Vite bundle ==="
(cd apps/studio && npm run build)
rm -rf site/public/studio
mkdir -p site/public/studio
cp -r apps/studio/dist/. site/public/studio/

echo "=== [3/4] Building release CLI & exporting 18 showcase pieces ==="
cargo build --release --bin tambour
rm -rf site/public/gallery/*.png site/public/gallery/*.tmb site/public/gallery/*.dst site/public/gallery/*.pes site/public/gallery/*.jef site/public/gallery/*.exp site/public/gallery/*.vp3 site/public/gallery/*.pdf
./target/release/tambour showcase --export-all site/public/gallery --formats tmb,dst,pes,jef,exp,vp3,png,pdf

echo "=== [4/4] Optimizing showcase gallery PNGs for web ==="
if command -v magick >/dev/null 2>&1; then
  for f in site/public/gallery/*.png; do
    magick "$f" -resize 720x720 -strip -define png:compression-level=9 "$f.tmp" && mv -f "$f.tmp" "$f"
  done
fi

echo "Done. Sizes:"
du -sh site/public/studio site/public/gallery
