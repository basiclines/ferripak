#!/bin/bash
# Build a Rust game for Ferripak: WebAssembly bytecode plus native code for the Raspberry Pi 3.
# Usage: scripts/games/package.sh GAME_DIR [OUT_DIR] (default: games/dist/linux-aarch64).
# The game's Cargo.toml names it with [package.metadata.ferripak] title = "...".
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
source "$root/scripts/helpers/target.sh"
game=$(realpath "${1:?usage: package.sh GAME_DIR [OUT_DIR]}")
out=${2:-$root/games/dist/$target}
[[ -f $game/Cargo.toml ]] || { echo "No Cargo.toml in $game" >&2; exit 1; }

# Build from the game's folder so its workspace and toolchain apply.
metadata=$(cd "$game" && cargo metadata --format-version 1 --no-deps)
{ read -r name; read -r title; read -r target_dir; } < <(python3 -c '
import json, sys
meta, manifest = json.load(sys.stdin), sys.argv[1]
package = next(p for p in meta["packages"] if p["manifest_path"] == manifest)
print(package["name"].replace("-", "_"))
metadata = package["metadata"] or {}
print(metadata.get("ferripak", {}).get("title") or metadata.get("rustro", {}).get("title") or package["name"])
print(meta["target_directory"])
' "$game/Cargo.toml" <<<"$metadata")
(cd "$game" && cargo build --quiet --release --target wasm32-unknown-unknown)

mkdir -p "$out"
cp "$target_dir/wasm32-unknown-unknown/release/$name.wasm" "$out/$title.wasm"
if [[ $target == macos-aarch64 ]]; then
  echo "Packaged: $out/$title.wasm (macOS AOT is not verified yet)"
  exit 0
fi
"$root/scripts/games/helpers/aot.sh" "$out/$title.wasm" "$out/$title.aot" >/dev/null
echo "Packaged: $out/$title.wasm and $out/$title.aot"
