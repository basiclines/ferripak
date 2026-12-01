#!/bin/bash
# Compile a game's WebAssembly into native code for the Raspberry Pi 3 (Cortex-A53).
# Usage: scripts/games/helpers/aot.sh GAME.wasm [GAME.aot]. Needs Docker; builds the wamrc image once.
set -euo pipefail
root=$(cd "$(dirname "$0")/../../.." && pwd)
source "$root/scripts/helpers/target.sh"
if [[ $target == macos-aarch64 ]]; then
  echo "macOS AOT is not verified yet. Use the portable .wasm package." >&2
  exit 1
fi
input=${1:?usage: aot.sh GAME.wasm [GAME.aot]}
output=${2:-${input%.wasm}.aot}
[[ -f $input ]] || { echo "No such game: $input" >&2; exit 1; }
in_dir=$(cd "$(dirname "$input")" && pwd)
mkdir -p "$(dirname "$output")"
out_dir=$(cd "$(dirname "$output")" && pwd)

wamr=$("$root/scripts/core/helpers/fetch-wamr.sh")
image=ferripak-wamrc:$(cat "$wamr/.version")
if ! docker image inspect "$image" >/dev/null 2>&1; then
  docker build -t "$image" -f "$root/scripts/games/helpers/wamrc.Dockerfile" "$wamr"
fi
# The core's runtime has SIMD off, so the native code must not use it either.
docker run --rm --user "$(id -u):$(id -g)" -v "$in_dir:/in:ro" -v "$out_dir:/out" "$image" \
  "${aot_flags[@]}" \
  -o "/out/$(basename "$output")" "/in/$(basename "$input")"
echo "Compiled: $out_dir/$(basename "$output")"
