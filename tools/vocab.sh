#!/usr/bin/env bash
# Regenerates crates/kiln_overture/src/taxonomy.rs from the places of kiln_overture::RELEASE, with duckdb.
set -euo pipefail
cd "$(dirname "$0")/.."

out=crates/kiln_overture/src/taxonomy.rs
release=$(sed -n 's/^pub const RELEASE: &str = "\(.*\)";$/\1/p' crates/kiln_overture/src/lib.rs)
[[ -n $release ]] || { echo "no RELEASE in crates/kiln_overture/src/lib.rs" >&2; exit 1; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

duckdb <<SQL
INSTALL httpfs;
LOAD httpfs;
CREATE SECRET (TYPE s3, REGION 'us-west-2');
CREATE TABLE pairs AS
  SELECT DISTINCT basic_category, taxonomy.primary AS taxonomy_primary
  FROM read_parquet('s3://overturemaps-us-west-2/release/$release/theme=places/type=place/*');
COPY (SELECT DISTINCT basic_category FROM pairs WHERE basic_category IS NOT NULL)
  TO '$tmp/basic_category' (FORMAT csv, HEADER false, QUOTE '');
COPY (SELECT DISTINCT taxonomy_primary FROM pairs WHERE taxonomy_primary IS NOT NULL)
  TO '$tmp/taxonomy_primary' (FORMAT csv, HEADER false, QUOTE '');
SQL

list() {
  echo "pub(crate) const $1: &[&str] = &["
  LC_ALL=C sort -u "$tmp/$2" | sed 's/.*/    "&",/'
  echo "];"
}

{
  echo "// Places have no subtype or class column; these are the values of the two columns that key them,"
  echo "// as present in release $release (schema 2.0.0 leaves both open), sorted bytewise."
  echo
  list BASIC_CATEGORIES basic_category
  echo
  list TAXONOMY_PRIMARY taxonomy_primary
} > "$out"
echo "wrote $out for $release"
