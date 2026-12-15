#!/bin/sh
# Builds the TypeScript SDK into sdk/typescript/dist/: mosaic.js, mosaic.d.ts and the wasm core with its bindings.
set -eu
cd "$(dirname "$0")/../.."
want=$(awk '$0 == "name = \"wasm-bindgen\"" { getline; gsub(/version = |"/, ""); print; exit }' Cargo.lock)
have=$(wasm-bindgen --version 2>/dev/null | awk '{ print $2 }')
if [ "$have" != "$want" ]; then
  echo "build.sh: the wasm-bindgen CLI is ${have:-not installed}, but Cargo.lock has wasm-bindgen $want." >&2
  echo "build.sh: they must be equal: cargo install wasm-bindgen-cli --version $want" >&2
  exit 1
fi
cargo build --release --target wasm32-unknown-unknown -p mosaic_web
rm -rf sdk/typescript/dist
wasm-bindgen --target web --remove-name-section --remove-producers-section --out-dir sdk/typescript/dist target/wasm32-unknown-unknown/release/mosaic_web.wasm
tsc -p sdk/typescript
