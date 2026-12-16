#!/usr/bin/env bash
# Builds every release file into dist/: Kiln and Mosaic binaries, the three SDKs and SHA256SUMS.
set -euo pipefail
cd "$(dirname "$0")/.."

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
  cargo zigbuild --release --locked -p kiln -p mosaic_cli --target "$spec"
  cp "target/$target/release/kiln" "dist/kiln-$version-$target"
  cp "target/$target/release/mosaic" "dist/mosaic-$version-$target"
done

sdk/swift/build.sh
ditto -c -k --keepParent sdk/swift/MosaicCore.xcframework "dist/MosaicCore-$version.xcframework.zip"

sdk/typescript/build.sh
pnpm --dir sdk/typescript pack --pack-destination ../../dist

gradle -p sdk/kotlin assembleRelease
cp sdk/kotlin/build/outputs/aar/*-release.aar "dist/mosaic-$version.aar"

(cd dist && shasum -a 256 kiln-* MosaicCore-* mosaic-* > SHA256SUMS)
ls -l dist
