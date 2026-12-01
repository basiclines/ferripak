#!/bin/bash
# Run the built core on this target's GPU without a display and check what it draws.
# Plays the test cart as bytecode, and as native code when the target's test_cart.aot exists
# Compile the native cartridge on a Mac with scripts/games/helpers/aot.sh; see DEVELOPMENT.md.
# Usage: scripts/core/check.sh [DIST] (default: dist/linux-aarch64/).
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
source "$root/scripts/helpers/target.sh"
require_target_host
dist=$(realpath "${1:-$root/dist/$target}")
harness=$root/harness/headless.sh
work=$root/.build/$rust_target
mkdir -p "$work"
cargo build --quiet --release --target wasm32-unknown-unknown --target-dir "$root/.build/test-cart" \
  --manifest-path "$root/scripts/core/helpers/test-cart/Cargo.toml"
cp "$root/.build/test-cart/wasm32-unknown-unknown/release/test_cart.wasm" "$work/test_cart.wasm"

cycles=2
failed=0
fail() { echo "FAIL $(basename "$cart"): $1"; failed=1; }
expect() { # expect FRAME R G B WHAT: in every cycle, the centre pixel after FRAME is within 2 of R G B
  local lines
  lines=$(grep "^probe $1 " <<<"$output") || true
  if [[ $(grep -c . <<<"$lines") != "$cycles" ]] ||
    ! awk -v r="$2" -v g="$3" -v b="$4" '($3-r)^2 > 4 || ($4-g)^2 > 4 || ($5-b)^2 > 4 { bad = 1 } END { exit bad }' <<<"$lines"; then
    fail "frame $1 should be $5 ($2 $3 $4), got: $(tr '\n' ';' <<<"$lines")"
  fi
}

for cart in "$work/test_cart.wasm" "$work/test_cart.aot"; do
  if [[ ! -f $cart ]]; then
    if [[ $target == macos-aarch64 ]]; then
      echo "SKIP $(basename "$cart"): macOS AOT is not verified yet"
    else
      echo "SKIP $(basename "$cart"): compile it on a Mac with scripts/games/helpers/aot.sh"
    fi
    continue
  fi
  kind=$([[ $cart == *.aot ]] && echo native || echo bytecode)
  output=$("$harness" "$dist/ferripak_libretro.$core_ext" "$cart" --frames 60 --cycles "$cycles" --probe 5 \
    --hold UP@10-12 --probe 10 --hold DOWN@20-22 --probe 20 \
    --hold LEFT@30-32 --probe 30 --hold RIGHT@40-42 --probe 40 --probe 43 --hold A@45-45 \
    --hold B@50-51 --probe 50 --hold L2@55-56 --probe 55 2>&1) || fail "the harness failed"
  echo "$output"
  grep -q "Loaded $kind" <<<"$output" || fail "should load as $kind"
  [[ $(grep -c "game: hello from the test cart" <<<"$output") == "$cycles" ]] || fail "start should trace once per load"
  [[ $(grep -c "game: loads 1$" <<<"$output") == "$cycles" ]] || fail "each load should start with an empty save"
  # The SDK sends 800 stereo frames (1/60 s at 48 kHz) after every update; A starts a tone.
  [[ $(grep -c "^audio_frames 48000 loud [1-9]" <<<"$output") == "$cycles" ]] ||
    fail "60 frames should send 48000 audio frames with the tone in them: $(grep audio_frames <<<"$output" | tr '\n' ';')"

  expect 5 38 38 43 "dark grey with no input"
  expect 10 230 26 26 "red on the first frame Up is held"
  expect 20 26 204 51 "green while Down is held"
  expect 30 26 77 230 "blue while Left is held"
  expect 40 230 204 26 "yellow while Right is held"
  expect 43 38 38 43 "dark grey after release"
  expect 50 255 0 255 "the magenta square while B is held"
  expect 55 0 255 255 "the cyan texture it rendered off screen while L2 is held"

  # RetroArch keeps the save RAM in an .srm file between loads.
  save=$(mktemp)
  output=$("$harness" "$dist/ferripak_libretro.$core_ext" "$cart" --frames 2 --cycles 2 --save "$save" 2>&1) ||
    fail "the harness failed with a save file"
  rm -f "$save"
  [[ $(grep -o "game: loads [0-9]*" <<<"$output" | tr '\n' ';') == "game: loads 1;game: loads 2;" ]] ||
    fail "the save should count both loads: $output"

  # RetroArch draws our picture by sampling its texture, then leaves the texture bound. Each frame
  # should still be one GPU job for the game plus one for RetroArch, not one per draw. VC4 only.
  output=$("$harness" "$dist/ferripak_libretro.$core_ext" "$cart" --frames 10 --hold B@0-9 2>&1) ||
    fail "the harness failed drawing the square"
  jobs=$(grep "^gpu_jobs" <<<"$output" | cut -d' ' -f2)
  if [[ $jobs == 0 ]]; then
    echo "SKIP GPU job count: not a VC4 GPU"
  elif ((jobs > 20)); then
    fail "10 frames with a draw should take 20 GPU jobs, took $jobs"
  fi

  # Select makes the cart read outside its memory. The core should stop the game, not crash.
  output=$("$harness" "$dist/ferripak_libretro.$core_ext" "$cart" --frames 10 --hold SELECT@5-5 2>&1) ||
    fail "the core crashed when the game trapped"
  grep -q "The game stopped: .*out of bounds" <<<"$output" || fail "a trap should stop the game: $output"

  # The other buttons misuse the host API. The core should refuse the call and stop the game.
  for trap in "START:is a buffer, not a program" "L:needs a bound ARRAY_BUFFER" \
    "R:needs a bound ELEMENT_ARRAY_BUFFER" "R2:needs 16 bytes for 2 x 2, got 15" \
    "L3:framebuffer_texture_2d needs a bound framebuffer" "X:vertex shader failed" \
    "Y:audio needs whole stereo frames"; do
    output=$("$harness" "$dist/ferripak_libretro.$core_ext" "$cart" --frames 10 --hold "${trap%%:*}@5-5" 2>&1) ||
      fail "the core crashed when ${trap%%:*} misused the GPU"
    grep -q "The game stopped: .*${trap#*:}" <<<"$output" || fail "${trap%%:*} should stop the game with '${trap#*:}': $output"
  done
done
[[ $failed == 0 ]] && echo "PASS"
exit $failed
