#!/bin/bash
# Build WAMR and the core into DIST (default: dist/linux-aarch64/).
# Usage: scripts/core/build.sh [DIST]. Set JOBS to limit parallel compiles (2 on a Raspberry Pi 3).
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
source "$root/scripts/helpers/target.sh"
require_target_host
dist=${1:-$root/dist/$target}
mkdir -p "$dist"
dist=$(cd "$dist" && pwd)
build=$root/.build/$rust_target/wamr-build
wamr=$("$root/scripts/core/helpers/fetch-wamr.sh")
# Only the runtime: the interpreter for .wasm, the loader for .aot, no libc or SIMD for games.
cmake -S "$wamr" -B "$build" -DCMAKE_BUILD_TYPE=Release \
  -DWAMR_BUILD_PLATFORM="$wamr_platform" -DWAMR_BUILD_TARGET="$wamr_arch" \
  -DWAMR_BUILD_INTERP=1 -DWAMR_BUILD_FAST_INTERP=1 -DWAMR_BUILD_AOT=1 \
  -DWAMR_BUILD_LIBC_BUILTIN=0 -DWAMR_BUILD_LIBC_WASI=0 -DWAMR_BUILD_SIMD=0 -DCMAKE_POSITION_INDEPENDENT_CODE=ON >/dev/null
cmake --build "$build" --target vmlib ${JOBS:+-j "$JOBS"}
if [[ $target == macos-aarch64 ]]; then
  bash "$root/scripts/core/helpers/mac-graphics.sh"
fi
cargo build --release --target "$rust_target" --manifest-path "$root/Cargo.toml" ${JOBS:+--jobs "$JOBS"}
mkdir -p "$dist"
install -m 755 "$root/target/$rust_target/release/libferripak_libretro.$core_ext" "$dist/ferripak_libretro.$core_ext"
install -m 644 "$root/ferripak_libretro.info" "$dist/ferripak_libretro.info"
if [[ $target == macos-aarch64 ]]; then
  sed -e 's/^required_hw_api = .*/required_hw_api = "Vulkan >= 1.0"/' \
    -e 's/^supported_extensions = .*/supported_extensions = "wasm"/' \
    -e 's/^description = .*/description = "Runs WebAssembly games through WAMR and Vulkan over Metal (experimental macOS backend)."/' \
    "$root/ferripak_libretro.info" > "$dist/ferripak_libretro.info"
fi
echo "Built: $dist"
