#!/bin/sh
set -eu
root=$(cd "$(dirname "$0")/../../.." && pwd)
dest="$TARGET_BUILD_DIR/$UNLOCALIZED_RESOURCES_FOLDER_PATH"
missing=0
for file in tools/viewer/tiles/world.pmtiles tools/viewer/tiles/rome.pmtiles tools/viewer/tiles/milan.pmtiles \
  tools/viewer/tiles/florence.pmtiles tools/viewer/tiles/venice.pmtiles tools/viewer/tiles/naples.pmtiles tools/venues/out/venues.json \
  tools/venues/out/images tools/venues/out/pictures examples/look/style.toml examples/look/fonts examples/look/models; do
  if [ ! -e "$root/$file" ]; then
    echo "error: $root/$file is missing" >&2
    missing=1
  fi
done
[ "$missing" -eq 0 ] || exit 1
mkdir -p "$dest"
for name in world rome milan florence venice naples; do
  cp -p "$root/tools/viewer/tiles/$name.pmtiles" "$dest/"
done
rm -f "$dest/rome_boreal.pmtiles"
rm -rf "$dest/venues" "$dest/look"
cp -RLp "$root/tools/venues/out" "$dest/venues"
cp -RLp "$root/examples/look" "$dest/look"
