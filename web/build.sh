#!/bin/sh
# Builds the wasm core into web/. Needs Emscripten (emcc) and `rustup target add wasm32-unknown-emscripten`.
set -e
cd "$(dirname "$0")/.."
cargo build --release -p dram-web --target wasm32-unknown-emscripten
out=target/wasm32-unknown-emscripten/release
cp "$out/dram-web.js" "$out"/dram?web.wasm web/
# the list of games the page links to
python3 -c "import glob, json, re; json.dump([{'file': f, 'title': re.search(r'^title: *(.*)$', open(f).read(), re.M).group(1)} for f in sorted(glob.glob('carts/*.dram'))], open('web/carts.json', 'w'))"
echo "built. serve with: python3 -m http.server -d web 8000"
