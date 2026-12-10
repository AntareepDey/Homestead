#!/usr/bin/env bash
# Build: Rust -> wasm twice (threaded for cross-origin-isolated pages, single-threaded fallback), wasm-bindgen glue, bundle the TS shell into dist/.
set -euo pipefail
cd "$(dirname "$0")"
cat src/shaders/common.wgsl src/shaders/scene.wgsl src/shaders/grass.wgsl > target/scene.wgsl && naga target/scene.wgsl && naga src/shaders/post.wgsl  # shaders validated at build time, per the doc
cargo build --release --target wasm32-unknown-unknown
RUSTFLAGS='-C target-feature=+atomics,+bulk-memory,+mutable-globals -C link-arg=--shared-memory -C link-arg=--max-memory=1073741824 -C link-arg=--import-memory -C link-arg=--export=__wasm_init_tls -C link-arg=--export=__tls_size -C link-arg=--export=__tls_align -C link-arg=--export=__tls_base' \
  cargo +nightly-2026-12-01 build --release --target wasm32-unknown-unknown --features threads -Z build-std=panic_abort,std --target-dir target/mt
rm -rf dist && mkdir -p dist
wasm-bindgen --target web --no-typescript --out-dir dist/pkg target/wasm32-unknown-unknown/release/homestead.wasm
wasm-bindgen --target web --no-typescript --out-dir dist/pkg-mt target/mt/wasm32-unknown-unknown/release/homestead.wasm
if command -v wasm-opt >/dev/null; then
  wasm-opt -O3 dist/pkg/homestead_bg.wasm -o dist/pkg/homestead_bg.wasm
  wasm-opt -O3 --enable-threads --enable-bulk-memory dist/pkg-mt/homestead_bg.wasm -o dist/pkg-mt/homestead_bg.wasm
fi
cp web/index.html web/_headers web/sw.js dist/
cp -r web/assets dist/  # the dog's mesh and textures (tools/dogbake), fetched by the worker
# the glue resolves its .wasm next to itself; the worker picks pkg/ or pkg-mt/ at runtime
bun build web/main.ts --outfile dist/main.js --target browser
bun build web/worker.ts --outfile dist/worker.js --target browser
ls -la dist dist/pkg dist/pkg-mt
