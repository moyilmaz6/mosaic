#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
sdk/typescript/build.sh
tsc -p tools/viewer
