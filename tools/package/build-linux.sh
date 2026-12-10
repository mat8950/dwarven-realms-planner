#!/usr/bin/env bash
# Builds the Linux installers (AppImage, .deb, .rpm) on this PC, in an Ubuntu 22.04 container
# (tools/package/linux.Dockerfile) so that they run on systems older than the build machine.
#   tools/package/build-linux.sh      → target/linux/: the AppImage and its updater signature, the .deb, the .rpm
# The image is built once, then reused. The crates cache stays in ~/.cache/dr-planner/cargo-linux, and the Rust build
# in target/linux-build (kept apart from the host's own target/release).
# Needs: Docker. The bundles are signed for the updater with ~/.tauri/dr-planner.key and ~/.tauri/dr-planner.password
# (or TAURI_SIGNING_PRIVATE_KEY[_PASSWORD] already set).
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD

version=$(python3 -c 'import json; print(json.load(open("app/src-tauri/tauri.conf.json"))["version"])')
image=dr-planner-linux-build

if [ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ]; then
  [ -f ~/.tauri/dr-planner.key ] || { echo "No updater signing key (~/.tauri/dr-planner.key)." >&2; exit 1; }
  export TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.tauri/dr-planner.key)"
  export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(cat ~/.tauri/dr-planner.password 2>/dev/null || true)"
fi

docker build -q -t "$image" -f tools/package/linux.Dockerfile tools/package >/dev/null

# The sidecar and the UI are built on the host: the container only compiles the Rust side and bundles.
tools/extract/build-extractor.sh linux-x64
(cd app && npm run build)

cache="$HOME/.cache/dr-planner/cargo-linux"
mkdir -p "$cache" target/linux-build
docker run --rm --user "$(id -u):$(id -g)" \
  -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/repo/target/linux-build -e APPIMAGE_EXTRACT_AND_RUN=1 \
  -e TAURI_SIGNING_PRIVATE_KEY -e TAURI_SIGNING_PRIVATE_KEY_PASSWORD \
  -v "$root:/repo" -v "$cache:/cargo" -w /repo/app "$image" \
  sh -c 'rustup default stable >/dev/null 2>&1 || true; npx tauri build --bundles appimage,deb,rpm --config "{\"build\":{\"beforeBuildCommand\":\"\"}}"'

bundle=target/linux-build/release/bundle
out=target/linux
rm -rf "$out" && mkdir -p "$out"
cp "$bundle/appimage/Dwarven Realms Planner_${version}_amd64.AppImage" "$out/Dwarven-Realms-Planner-$version-linux-x86_64.AppImage"
cp "$bundle/appimage/Dwarven Realms Planner_${version}_amd64.AppImage.sig" "$out/Dwarven-Realms-Planner-$version-linux-x86_64.AppImage.sig"
cp "$bundle/deb/Dwarven Realms Planner_${version}_amd64.deb" "$out/Dwarven-Realms-Planner-$version-linux-amd64.deb"
cp "$bundle/rpm/Dwarven Realms Planner-${version}-1.x86_64.rpm" "$out/Dwarven-Realms-Planner-$version-linux-x86_64.rpm"
ls -la "$out"
