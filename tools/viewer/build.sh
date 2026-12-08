#!/bin/sh
# Builds the TypeScript SDK the viewer imports, then type-checks the viewer.
set -eu
cd "$(dirname "$0")/../.."
sdk/typescript/build.sh
tsc -p tools/viewer
