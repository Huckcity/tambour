# Tambour Studio Desktop (Tauri v2)

Native macOS, Linux, and Windows desktop shell wrapping the Tambour Atelier Web Studio (`apps/studio/dist`) with offline Ed25519 licence storage (`tambour-licence`) and direct local file saving.

## Architecture

- **Frontend:** `apps/studio/dist` (built by Vite + TypeScript + `tambour-wasm`)
- **Native Bridge:** `src-tauri/src/lib.rs` exposes four Tauri commands wired to `crates/tambour-licence`:
  - `read_installed_licence` — reads `TAMBOUR_LICENCE_KEY` or `~/.config/tambour/licence.key` and checks cached revocations.
  - `save_licence_key` — verifies a `TMB1.` key offline against the built-in Ed25519 verifying key and writes it to `~/.config/tambour/licence.key`.
  - `remove_licence_key` — deletes the stored key file from the user configuration directory.
  - `save_binary_file` — writes exported `.PES`, `.DST`, `.JEF`, `.EXP`, `.VP3`, `.SVG`, `.PNG`, `.PDF`, or `.TMB` bytes directly to disk.

## Prerequisites

- Rust 1.85+ (`edition = "2024"`)
- Node.js 20+ and `npm`
- Tauri v2 CLI (`cargo install tauri-cli --version "^2"`)
- Platform WebView libraries:
  - **Linux (Ubuntu/Debian):** `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev patchelf`
  - **macOS:** Xcode Command Line Tools
  - **Windows:** WebView2 Runtime (preinstalled on Windows 10/11)

## Development & Packaging

This package intentionally stays out of the root Cargo workspace so headless Linux CI runners can build and test all Rust crates without installing system GTK/WebKit libraries.

```bash
# 1. Build the studio frontend (including WASM bundle)
(cd apps/studio && npm install && npm run build)

# 2. Run desktop dev window
(cd apps/desktop/src-tauri && cargo tauri dev)

# 3. Build native release installers (.dmg / .AppImage / .deb / .msi)
(cd apps/desktop/src-tauri && cargo tauri build)
```
