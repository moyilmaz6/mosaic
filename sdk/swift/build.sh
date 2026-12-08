#!/bin/sh
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
export IPHONEOS_DEPLOYMENT_TARGET=18.0
for target in aarch64-apple-ios aarch64-apple-ios-sim; do
  cargo build --release -p mosaic_ios --target "$target"
done
out=sdk/swift/MosaicCore.xcframework
rm -rf "$out"
xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/libmosaic_ios.a -headers crates/mosaic_ios/include \
  -library target/aarch64-apple-ios-sim/release/libmosaic_ios.a -headers crates/mosaic_ios/include \
  -output "$out"
