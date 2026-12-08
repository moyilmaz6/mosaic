#!/bin/bash
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
out="$here/../../examples/look/fonts"
mkdir -p "$out"

while read -r name url sum; do
  [ -n "$name" ] || continue
  if [ -f "$out/$name" ] && [ "$(shasum -a 256 "$out/$name" | cut -d' ' -f1)" = "$sum" ]; then
    echo "have  $name"
    continue
  fi
  echo "fetch $name"
  curl --fail --silent --show-error --location --output "$out/$name.part" "$url"
  got=$(shasum -a 256 "$out/$name.part" | cut -d' ' -f1)
  if [ "$got" != "$sum" ]; then
    rm -f "$out/$name.part"
    echo "SHA-256 mismatch for $name: expected $sum, got $got" >&2
    exit 1
  fi
  mv "$out/$name.part" "$out/$name"
done < "$here/fonts.txt"
