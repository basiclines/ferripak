# Development

Run commands from the repository root. Examples target experimental macOS Apple Silicon. Setup: [Mac](README.md#build-and-run-experimental-macos), [Pi](README.md#build-and-install-raspberry-pi).

## Build

```sh
# Runtime -> dist/macos-aarch64/
FERRIPAK_TARGET=macos-aarch64 JOBS=2 scripts/core/build.sh

# SDK library only (normally built as part of each game)
cargo build --release -p ferripak-sdk --target wasm32-unknown-unknown

# Compile and package Snake -> games/dist/macos-aarch64/
FERRIPAK_TARGET=macos-aarch64 scripts/games/package.sh games/snake-fx
```

Replace `games/snake-fx` to package another game. Repackage affected games after SDK or raylib changes. Mac packages are `.wasm` only; Darwin AOT is not verified.

Upgrading an existing checkout? See [the Rustro compatibility notes](README.md#upgrading-from-rustro).

## Run in RetroArch

Set RetroArch's **Settings > Drivers > Video** to **vulkan**, then restart it. Launch Snake in one line:

```sh
/Applications/RetroArch.app/Contents/MacOS/RetroArch -L "$PWD/dist/macos-aarch64/ferripak_libretro.dylib" "$PWD/games/dist/macos-aarch64/Snake 3D FX.wasm"
```

Arrow keys steer, X restarts and Right Shift cycles FX. For Ultra/4K, open **F1 > Core Options > Video** and select **Ultra (Desktop)** and **3840x2160** separately.

## Headless harness

Runs the core on the GPU without a window. Supports scripted input, screenshots and reloads; reports startup time, frame timing, memory and audio counts.

```sh
# Automated core checks: input, pixels, audio, saves, traps and reloads
FERRIPAK_TARGET=macos-aarch64 scripts/core/check.sh

# Snake Ultra/4K: three loads, scripted input and a screenshot
harness/headless.sh dist/macos-aarch64/ferripak_libretro.dylib "games/dist/macos-aarch64/Snake 3D FX.wasm" --frames 600 --cycles 3 --hold RIGHT@5-7 --opt rustro_quality=ultra --opt rustro_resolution=3840x2160 --shot 20:.build/snake-ultra.ppm
```

Add `--paced` to run at the core's frame rate. Uncapped harness FPS is not windowed RetroArch FPS. See [all harness options](harness/README.md).

The `rustro_*` option keys are stable compatibility IDs; the platform and Rust APIs are named Ferripak.
