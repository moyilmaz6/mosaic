#!/usr/bin/env bash
# Release binaries for every shipped target into dist/, built with cargo-zigbuild.
set -euo pipefail
cd "$(dirname "$0")/.."

# Oldest glibc the Linux binaries run on.
GLIBC=2.28
TARGETS=(
  aarch64-apple-darwin
  x86_64-apple-darwin
  x86_64-unknown-linux-gnu
  aarch64-unknown-linux-gnu
)

version=$(cargo pkgid -p kiln | sed 's/.*[#@]//')
rm -rf dist
mkdir -p dist
for target in "${TARGETS[@]}"; do
  spec=$target
  [[ $target == *-linux-gnu ]] && spec=$target.$GLIBC
  cargo zigbuild --release --locked -p kiln --target "$spec"
  cp "target/$target/release/kiln" "dist/kiln-$version-$target"
done
(cd dist && shasum -a 256 kiln-* > SHA256SUMS)
ls -l dist
