#!/bin/bash
# Check the harness itself by playing fixture.c, a tiny software-rendered core. Linux only.
# Usage: harness/check.sh
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
core=$here/.build/fixture_libretro.so
mkdir -p "$here/.build"
cc -O2 -Wall -shared -fPIC -o "$core" "$here/fixture.c" -I"$here/../vendor/libretro"

failed=0
fail() { echo "FAIL: $1"; failed=1; }
shot=$(mktemp)
trap 'rm -f "$shot"' EXIT

output=$("$here/headless.sh" "$core" --frames 12 --hold UP@4-6 --hold B@6-8 \
  --probe 2 --probe 5 --probe 7 --probe 10 --shot 5:"$shot" 2>&1) || fail "the harness failed"
echo "$output"
! grep -q "^gl " <<<"$output" || fail "a software core should not open the GPU"
grep -qx "probe 2 38 38 43" <<<"$output" || fail "frame 2 should be grey"
grep -qx "probe 5 230 26 26" <<<"$output" || fail "frame 5 should be red while Up is held"
grep -qx "probe 7 230 26 26" <<<"$output" || fail "frame 7 should repeat the red frame while B is held"
grep -qx "probe 10 38 38 43" <<<"$output" || fail "frame 10 should be grey again"
[[ $(head -c 13 "$shot" | tr '\n' ' ') == "P6 64 36 255 " ]] || fail "the shot should be a 64x36 PPM"
[[ $(od -An -tu1 -j13 -N3 "$shot" | xargs) == "255 255 255" ]] || fail "the shot should start with the white band at the top"

output=$("$here/headless.sh" "$core" --frames 30 --paced 2>&1) || fail "the harness failed paced"
echo "$output"
awk '/^frames/ { ok = $4 >= 0.45 } END { exit !ok }' <<<"$output" || fail "30 paced frames at 60 fps should take about 0.5 s"

[[ $failed == 0 ]] && echo "PASS"
exit $failed
