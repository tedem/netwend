#!/usr/bin/env bash
# Writes latest.json, the file installed versions of Netwend look for updates in, to standard output:
# where each system's update is, and its signature.
#
#   scripts/update-manifest.sh v0.6.0 out > latest.json
#
# The folder holds the update files with their signatures (.sig) next to them. Needs jq.
set -euo pipefail

tag=$1
dir=$2
base="https://github.com/tedem/netwend/releases/download/$tag"

# The one file in the folder that ends in $1, as {signature, url}.
entry() {
  local files=("$dir"/*"$1")
  if [ ${#files[@]} -ne 1 ] || [ ! -s "${files[0]}" ] || [ ! -s "${files[0]}.sig" ]; then
    echo "update-manifest: expected one signed *$1 in $dir" >&2
    return 1
  fi
  jq -n --rawfile signature "${files[0]}.sig" --arg url "$base/$(basename "${files[0]}")" \
    '{signature: ($signature | rtrimstr("\n")), url: $url}'
}

mac=$(entry .app.tar.gz)
nsis=$(entry -setup.exe)
msi=$(entry .msi)

# An installed version looks for the kind of package it came from first (`-msi`), then for its system.
jq -n --arg version "${tag#v}" --argjson mac "$mac" --argjson nsis "$nsis" --argjson msi "$msi" '{
  version: $version,
  notes: "",
  pub_date: (now | todate),
  platforms: {
    "darwin-aarch64": $mac,
    "darwin-aarch64-app": $mac,
    "darwin-x86_64": $mac,
    "darwin-x86_64-app": $mac,
    "windows-x86_64": $nsis,
    "windows-x86_64-nsis": $nsis,
    "windows-x86_64-msi": $msi
  }
}'
