#!/bin/sh
# Builds the wasm core into web/. Needs Emscripten (emcc) and `rustup target add wasm32-unknown-emscripten`.
set -e
cd "$(dirname "$0")/.."
cargo build --release -p dram-web --target wasm32-unknown-emscripten
out=target/wasm32-unknown-emscripten/release
cp "$out/dram-web.js" "$out"/dram?web.wasm web/
echo "built. serve with: python3 -m http.server -d web 8000"
