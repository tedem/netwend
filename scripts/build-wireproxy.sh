#!/usr/bin/env bash
# Builds wireproxy, which Netwend runs to reach the user's own WireGuard server,
# from a pinned commit, and puts it where Tauri bundles it next to the app:
# apps/desktop/src-tauri/binaries/wireproxy-<target triple>. Only the macOS
# app carries it so far.
#
#   scripts/build-wireproxy.sh                          # this computer's target
#   scripts/build-wireproxy.sh universal-apple-darwin   # Apple silicon and Intel in one file
#
# Needs Go (the version wireproxy's go.mod asks for) and Git.
set -euo pipefail

REPO=https://github.com/windtf/wireproxy
# After v1.1.3, the latest release, whose SOCKS5 server lets everyone on the
# local network send UDP through the tunnel.
COMMIT=a4c5269015608fd202b61c746429ce9c278ae69e  # 2026-09-17

root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/apps/desktop/src-tauri/binaries"
target=${1:-$(rustc -vV | sed -n 's/^host: //p')}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
git clone --quiet --filter=blob:none "$REPO" "$work/wireproxy"
git -C "$work/wireproxy" checkout --quiet "$COMMIT"

# Builds for one Rust target triple into $2.
build() {
  local goos goarch
  case "$1" in
    aarch64-apple-darwin) goos=darwin goarch=arm64 ;;
    x86_64-apple-darwin) goos=darwin goarch=amd64 ;;
    x86_64-pc-windows-msvc) goos=windows goarch=amd64 ;;
    aarch64-pc-windows-msvc) goos=windows goarch=arm64 ;;
    *) echo "build-wireproxy: no Go target for $1" >&2; exit 1 ;;
  esac
  (cd "$work/wireproxy" && CGO_ENABLED=0 GOOS=$goos GOARCH=$goarch \
    go build -trimpath -ldflags='-s -w' -o "$2" ./cmd/wireproxy)
}

mkdir -p "$out"
case "$target" in
  universal-apple-darwin)
    build aarch64-apple-darwin "$work/wireproxy-arm64"
    build x86_64-apple-darwin "$work/wireproxy-amd64"
    lipo -create -output "$out/wireproxy-$target" "$work/wireproxy-arm64" "$work/wireproxy-amd64"
    ;;
  *windows*) build "$target" "$out/wireproxy-$target.exe" ;;
  *) build "$target" "$out/wireproxy-$target" ;;
esac
echo "build-wireproxy: built wireproxy $COMMIT for $target in $out"
