#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
CARGO_PROFILE_RELEASE_STRIP=none cargo build --locked --release -p chordclaw-wasm --all-features --target wasm32-unknown-unknown --target-dir target
wasm-bindgen --target nodejs --out-dir target/wasm-bench target/wasm32-unknown-unknown/release/chordclaw_wasm.wasm
node scripts/bench-wasm.cjs
