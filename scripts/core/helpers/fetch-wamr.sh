#!/bin/bash
# Download the pinned WAMR source into .build/wamr once and print its path.
# Usage: scripts/core/helpers/fetch-wamr.sh
set -euo pipefail
root=$(cd "$(dirname "$0")/../../.." && pwd)
version=2.4.6
sha256=6a8de3f74671a72698b4bd61a96c1ce8966db077b2adad7b720757cfd9caff62
dir=$root/.build/wamr
if [[ $(cat "$dir/.version" 2>/dev/null) != "$version" ]]; then
  archive=$root/.build/wamr-$version.tar.gz
  mkdir -p "$root/.build"
  curl -fsSL -o "$archive" "https://github.com/bytecodealliance/wasm-micro-runtime/archive/refs/tags/WAMR-$version.tar.gz"
  echo "$sha256  $archive" | sha256sum -c --quiet - 2>/dev/null || echo "$sha256  $archive" | shasum -a 256 -c --quiet -
  rm -rf "$dir" && mkdir -p "$dir"
  tar -xzf "$archive" -C "$dir" --strip-components=1
  rm "$archive"
  echo "$version" >"$dir/.version"
fi
echo "$dir"
