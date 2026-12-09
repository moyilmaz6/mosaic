#!/bin/sh
set -eu
root=$(cd "$(dirname "$0")/../../.." && pwd)
dest="$TARGET_BUILD_DIR/$UNLOCALIZED_RESOURCES_FOLDER_PATH"
missing=0
for file in tools/viewer/tiles/world.pmtiles tools/viewer/tiles/rome.pmtiles tools/venues/out/venues.json \
  tools/venues/out/images tools/venues/out/pictures examples/look/style.toml examples/look/fonts examples/look/models; do
  if [ ! -e "$root/$file" ]; then
    echo "error: $root/$file is missing" >&2
    missing=1
  fi
done
[ "$missing" -eq 0 ] || exit 1
mkdir -p "$dest"
cp -p "$root/tools/viewer/tiles/world.pmtiles" "$root/tools/viewer/tiles/rome.pmtiles" "$dest/"
rm -f "$dest/rome_boreal.pmtiles"
if [ -e "$root/tools/viewer/tiles/rome_boreal.pmtiles" ]; then
  cp -p "$root/tools/viewer/tiles/rome_boreal.pmtiles" "$dest/"
fi
rm -rf "$dest/venues" "$dest/look"
cp -RLp "$root/tools/venues/out" "$dest/venues"
cp -RLp "$root/examples/look" "$dest/look"
