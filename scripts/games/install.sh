#!/bin/bash
# Copy packaged games into the games folder and rebuild RetroArch's "Ferripak" playlist.
# Usage: scripts/games/install.sh GAME.aot|GAME.wasm... Set FERRIPAK_GAMES to change the folder.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
source "$root/scripts/helpers/target.sh"
require_target_host
(( $# )) || { echo "usage: install.sh GAME.aot|GAME.wasm..." >&2; exit 1; }
# Keep the existing content path so game files and adjacent saves do not move during the rebrand.
games=${FERRIPAK_GAMES:-${RUSTRO_GAMES:-$HOME/Games/rustro}}
source "$root/scripts/helpers/retroarch-paths.sh"
core=$cores/ferripak_libretro.$core_ext
[[ -e $core ]] || { echo "No Ferripak Core at $core. Run scripts/core/install.sh first." >&2; exit 1; }
for game in "$@"; do
  [[ ($game == *.aot || $game == *.wasm) && -f $game ]] || { echo "Not a .aot or .wasm file: $game" >&2; exit 1; }
  if [[ $target == macos-aarch64 && $game == *.aot ]]; then
    echo "macOS AOT is not verified yet. Install the .wasm package." >&2
    exit 1
  fi
done
mkdir -p "$games" "$playlists"
games=$(cd "$games" && pwd)
install -m 644 "$@" "$games/"
python3 "$root/scripts/games/helpers/playlist.py" "$games" "$core" "$playlists/Ferripak.lpl"
echo "Games: $games"
