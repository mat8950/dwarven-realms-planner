#!/usr/bin/env bash
# A release in one command, built on this PC (faster than GitHub Actions), then sent to GitHub:
#   tools/package/release.sh             build Windows and Linux, put them in the draft release v<version>,
#                                        write latest.json; the release stays a draft to check
#   tools/package/release.sh --publish   the same, then publish it: the installed apps offer the update
# Options:
#   --skip-build   upload what target/windows and target/linux already hold for this version
#   --macos        also build macOS on GitHub (no Mac here; needs the repository's signing secrets) and wait for it
#
# Steps:
#   1. the version of tauri.conf.json, Cargo.toml and package.json must agree; the tree must be committed;
#      HEAD is pushed (the release names the commit it was built from);
#   2. tools/package/release-windows.sh  → target/windows/ (setup.exe + .sig; cargo-xwin, NSIS in Docker);
#   3. tools/package/build-linux.sh      → target/linux/   (AppImage + .sig, .deb, .rpm; Ubuntu 22.04 in Docker);
#   4. the draft release v<version> is created or updated (notes: tools/package/release-notes.md), files replaced;
#   5. tools/package/update-manifest.sh writes latest.json from the .sig files (what the updater reads);
#   6. --publish: the release becomes the latest one.
set -euo pipefail
cd "$(dirname "$0")/../.."

publish=0 build=1 macos=0
for a in "$@"; do
  case "$a" in
    --publish) publish=1 ;;
    --skip-build) build=0 ;;
    --macos) macos=1 ;;
    *) echo "unknown option $a" >&2; exit 1 ;;
  esac
done

version=$(python3 -c 'import json; print(json.load(open("app/src-tauri/tauri.conf.json"))["version"])')
tag="v$version"
cargo_v=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
npm_v=$(python3 -c 'import json; print(json.load(open("app/package.json"))["version"])')
[ "$cargo_v" = "$version" ] && [ "$npm_v" = "$version" ] || { echo "Versions differ: tauri.conf.json $version, Cargo.toml $cargo_v, package.json $npm_v." >&2; exit 1; }

[ -z "$(git status --porcelain)" ] || { echo "Commit the changes first: the release is built from HEAD." >&2; exit 1; }
git push -q
git fetch -q origin
[ "$(git rev-parse HEAD)" = "$(git rev-parse '@{u}')" ] || { echo "HEAD is not on GitHub." >&2; exit 1; }
head=$(git rev-parse HEAD)

if gh release view "$tag" --json isDraft -q .isDraft 2>/dev/null | grep -q false; then
  echo "$tag is already published: raise the version first." >&2
  exit 1
fi

if [ $build = 1 ]; then
  echo "== Windows"
  tools/package/release-windows.sh
  echo "== Linux"
  tools/package/build-linux.sh
fi

files=(target/windows/*-"$version"-* target/linux/*-"$version"-*)
for f in "${files[@]}"; do [ -f "$f" ] || { echo "Missing $f: build first." >&2; exit 1; }; done

echo "== GitHub release $tag"
if gh release view "$tag" >/dev/null 2>&1; then
  gh release edit "$tag" --target "$head" --notes-file tools/package/release-notes.md >/dev/null
  gh release upload "$tag" "${files[@]}" --clobber
else
  gh release create "$tag" "${files[@]}" --draft --target "$head" \
    --title "Dwarven Realms Planner $tag" --notes-file tools/package/release-notes.md
fi

if [ $macos = 1 ]; then
  echo "== macOS (GitHub Actions)"
  gh workflow run release.yml -f platform=macos -f tag="$tag"
  sleep 10
  run=$(gh run list --workflow release.yml -L 1 --json databaseId -q '.[0].databaseId')
  gh run watch "$run" --exit-status
fi

echo "== latest.json"
tools/package/update-manifest.sh "$tag"

if [ $publish = 1 ]; then
  gh release edit "$tag" --draft=false --latest >/dev/null
fi
gh release view "$tag" --json url,isDraft,assets -q '.url + (if .isDraft then " (draft)" else " (published)" end) + "\n" + ([.assets[].name] | join("\n"))'
