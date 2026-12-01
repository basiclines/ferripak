#!/bin/bash
# Play a libretro core without a display: harness/headless.sh CORE [CONTENT] [options]. Linux only.
# Builds the harness into .build/ on first use and after its sources change. Options: README.md.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
case $(uname -sm) in
  Linux*) platform=$here/platform/linux.c ;;
  "Darwin arm64") platform=$here/platform/macos.cpp ;;
  *) echo "Unsupported harness host: $(uname -sm)" >&2; exit 1 ;;
esac
binary=$here/.build/$(uname -s)-$(uname -m)/headless
if [[ ! -x $binary || $here/headless.c -nt $binary || $here/platform.h -nt $binary || $platform -nt $binary || $here/graphics_gl.c -nt $binary ]]; then
  mkdir -p "$(dirname "$binary")"
  if [[ $(uname -s) == Darwin ]]; then
    cc -O2 -Wall -c "$here/headless.c" -I"$here/../vendor/libretro" -o "$binary.o"
    c++ -std=c++17 -O2 -Wall -Wextra -Wno-missing-field-initializers -o "$binary" \
      "$binary.o" "$platform" -I"$here/../vendor/libretro" -I"$(brew --prefix)/include"
  else
    cc -O2 -Wall -rdynamic -o "$binary" "$here/headless.c" "$here/graphics_gl.c" "$platform" \
      -I"$here/../vendor/libretro" -lEGL -lGLESv2 -lgbm -ldl
  fi
fi
exec "$binary" "$@"
