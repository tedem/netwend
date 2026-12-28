#!/usr/bin/env bash
# Builds Arti, the Tor Project's Tor client, which Netwend runs for the Tor
# route, from a pinned release, and puts it where Tauri bundles it next to the
# app: apps/desktop/src-tauri/binaries/arti-<target triple>.
#
#   scripts/build-arti.sh                          # this computer's target
#   scripts/build-arti.sh universal-apple-darwin   # Apple silicon and Intel in one file
#   scripts/build-arti.sh x86_64-pc-windows-msvc
#
# Needs Rust (the version Arti's Cargo.toml asks for) and Git.
set -euo pipefail

REPO=https://gitlab.torproject.org/tpo/core/arti.git
COMMIT=1feb307b60d84e6e87d5477728d2465b785e2f42  # arti-v2.9.0, 2026-12-01

# A client only: no relay, no onion services of its own. SQLite is built in, and
# directory compression is left out, since it may link a library of this
# computer that others don't have.
FEATURES=tokio,native-tls,harden,onion-service-client,vanguards,static-sqlite

root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/apps/desktop/src-tauri/binaries"
target=${1:-$(rustc -vV | sed -n 's/^host: //p')}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
git clone --quiet --filter=blob:none --no-checkout "$REPO" "$work/arti"
git -C "$work/arti" checkout --quiet "$COMMIT"

# Builds for one Rust target triple into $2.
build() {
  local suffix=
  case "$1" in *windows*) suffix=.exe ;; esac
  (cd "$work/arti" && CARGO_TARGET_DIR="$work/target" CARGO_PROFILE_RELEASE_STRIP=true \
    cargo build --release --locked -p arti --target "$1" --no-default-features --features "$FEATURES")
  cp "$work/target/$1/release/arti$suffix" "$2"
}

mkdir -p "$out"
case "$target" in
  universal-apple-darwin)
    build aarch64-apple-darwin "$work/arti-arm64"
    build x86_64-apple-darwin "$work/arti-amd64"
    lipo -create -output "$out/arti-$target" "$work/arti-arm64" "$work/arti-amd64"
    ;;
  *windows*) build "$target" "$out/arti-$target.exe" ;;
  *) build "$target" "$out/arti-$target" ;;
esac
echo "build-arti: built Arti $COMMIT for $target in $out"
