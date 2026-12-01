#!/bin/bash
# Install a built core into RetroArch. Close RetroArch first.
# Usage: scripts/core/install.sh [DIST] (default: dist/linux-aarch64/).
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
source "$root/scripts/helpers/target.sh"
require_target_host
dist=$(realpath "${1:-$root/dist/$target}")
source "$root/scripts/helpers/retroarch-paths.sh"
as_owner() { # as_owner DIR COMMAND...: use sudo only where the folder is not ours
  local dir=$1; shift
  if [[ -w $dir ]]; then "$@"; else sudo "$@"; fi
}

mkdir -p "$cores" "$info" 2>/dev/null || true
as_owner "$cores" install -m 755 "$dist/ferripak_libretro.$core_ext" "$cores/ferripak_libretro.$core_ext"
as_owner "$info" install -m 644 "$dist/ferripak_libretro.info" "$info/ferripak_libretro.info"
echo "Core: $cores/ferripak_libretro.$core_ext"
