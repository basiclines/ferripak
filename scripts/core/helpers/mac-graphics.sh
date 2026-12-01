#!/bin/bash
# Build the pinned legacy-GLSL compiler used only by the Mac Vulkan backend.
set -euo pipefail
root=$(cd "$(dirname "$0")/../../.." && pwd)
version=16.6.0
sha=9c09b901149c729df745057dafa815278aaa101b84d2b6e14f16a42de52f97f2
work=$root/.build/macos-graphics
source=$work/glslang-$version
build=$work/glslang-build
if [[ ! -f $source/CMakeLists.txt ]]; then
  mkdir -p "$work"
  archive=$work/glslang-$version.tar.gz
  curl -fsSL "https://github.com/KhronosGroup/glslang/archive/refs/tags/$version.tar.gz" -o "$archive"
  echo "$sha  $archive" | shasum -a 256 -c --status
  tar -xzf "$archive" -C "$work"
fi
cmake -S "$source" -B "$build" -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF \
  -DENABLE_OPT=OFF -DENABLE_GLSLANG_BINARIES=OFF -DGLSLANG_TESTS=OFF \
  -DENABLE_HLSL=OFF -DCMAKE_POSITION_INDEPENDENT_CODE=ON >/dev/null
cmake --build "$build" --target glslang SPIRV glslang-default-resource-limits --parallel "${JOBS:-2}"
