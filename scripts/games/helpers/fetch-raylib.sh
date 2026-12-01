#!/bin/bash
# Download the pinned raylib source and WASI libc into .build once. raylib/build.rs runs this.
# Usage: scripts/games/helpers/fetch-raylib.sh
set -euo pipefail
root=$(cd "$(dirname "$0")/../../.." && pwd)

# fetch NAME VERSION SHA256 URL: unpack URL into .build/NAME unless that version is already there.
fetch() {
  local dir=$root/.build/$1 archive=$root/.build/$1-$2.tar.gz
  [[ $(cat "$dir/.version" 2>/dev/null) == "$2" ]] && return
  mkdir -p "$root/.build"
  curl -fsSL -o "$archive" "$4"
  echo "$3  $archive" | sha256sum -c --quiet - 2>/dev/null || echo "$3  $archive" | shasum -a 256 -c --quiet -
  rm -rf "$dir" && mkdir -p "$dir"
  tar -xzf "$archive" -C "$dir" --strip-components=1
  rm "$archive"
  echo "$2" >"$dir/.version"
}

fetch raylib 6.2 df7a13129b1bec9e73a6962efff170beba310ee6eab8f94cd000b7316b4db5ee \
  https://github.com/raysan5/raylib/archive/refs/tags/6.2.tar.gz
fetch wasi-sysroot 22.0 23881870d5a9c94df0529bc3e9b13682b7bbb07e5167555132fdc14e1faf1bb8 \
  https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-22/wasi-sysroot-22.0.tar.gz
