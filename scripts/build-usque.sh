#!/usr/bin/env bash
# Builds usque, the open source WARP client Netwend runs as its built-in WARP,
# from a pinned commit, and puts it where Tauri bundles it next to the app:
# apps/desktop/src-tauri/binaries/usque-<target triple>.
#
#   scripts/build-usque.sh                          # this computer's target
#   scripts/build-usque.sh universal-apple-darwin   # Apple silicon and Intel in one file
#   scripts/build-usque.sh x86_64-pc-windows-msvc
#
# Needs Go (the version usque's go.mod asks for) and Git.
set -euo pipefail

REPO=https://github.com/Diniboy1123/usque
COMMIT=671805cc9fd54748ace416710c886d556fb33bd0  # 2026-12-13, "register: feat: Add --key-type to enroll P-384 device keys"

root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/apps/desktop/src-tauri/binaries"
target=${1:-$(rustc -vV | sed -n 's/^host: //p')}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
git clone --quiet --filter=blob:none "$REPO" "$work/usque"
git -C "$work/usque" checkout --quiet "$COMMIT"

# Builds for one Rust target triple into $2.
build() {
  local goos goarch
  case "$1" in
    aarch64-apple-darwin) goos=darwin goarch=arm64 ;;
    x86_64-apple-darwin) goos=darwin goarch=amd64 ;;
    x86_64-pc-windows-msvc) goos=windows goarch=amd64 ;;
    aarch64-pc-windows-msvc) goos=windows goarch=arm64 ;;
    *) echo "build-usque: no Go target for $1" >&2; exit 1 ;;
  esac
  (cd "$work/usque" && CGO_ENABLED=0 GOOS=$goos GOARCH=$goarch \
    go build -trimpath -ldflags='-s -w' -o "$2" .)
}

mkdir -p "$out"
case "$target" in
  universal-apple-darwin)
    build aarch64-apple-darwin "$work/usque-arm64"
    build x86_64-apple-darwin "$work/usque-amd64"
    lipo -create -output "$out/usque-$target" "$work/usque-arm64" "$work/usque-amd64"
    ;;
  *windows*) build "$target" "$out/usque-$target.exe" ;;
  *) build "$target" "$out/usque-$target" ;;
esac
echo "build-usque: built usque $COMMIT for $target in $out"
