# Development

Setup, build, package, install and check Ferripak. Run commands from the repository root unless a command explicitly changes directory. Repository and code navigation live in [AGENTS.md](AGENTS.md); game descriptions and RetroPad controls live in [Built-in games](memory/features/built-in-games.md).

## Build and install the core

Install Rust through [rustup](https://rustup.rs), plus CMake, a C/C++ compiler, Python 3 and curl. The repository pins Rust 1.96.0 for the native workspace and 1.97.1 for games; both toolchain files request `wasm32-unknown-unknown`. If an existing toolchain lacks it, run `rustup target add wasm32-unknown-unknown` from the affected workspace.

The default `FERRIPAK_TARGET` is `linux-aarch64`. Core build, install and checks must run on the matching host; packaging Pi games can run on a Mac. Unknown targets fail explicitly. First builds download pinned dependencies into `.build/`; playing a packaged game needs no network.

### Raspberry Pi 3

Use Linux ARM64, native RetroArch and the compiler tools above. Headless checks also need `libegl-dev`, `libgles-dev` and `libgbm-dev`. The Rust pin avoids the Pi compiler crash recorded in [0013](memory/adr/0013-rustro-native-wasm-core.md#m1-runtime-done).

```sh
source ~/.cargo/env
JOBS=2 scripts/core/build.sh
scripts/core/check.sh
# Close RetroArch before replacing the installed core.
scripts/core/install.sh
```

The build produces `dist/linux-aarch64/ferripak_libretro.so` and its `.info` file. `JOBS=2` limits parallel compilation on the Pi.

### macOS Apple Silicon (experimental)

Install native [RetroArch](https://docs.libretro.com/guides/install-macos/), Xcode Command Line Tools and Homebrew's `cmake`, `vulkan-headers` and `spirv-cross`. Select RetroArch's **Settings > Drivers > Video > vulkan**, then restart it. There is no Apple OpenGL or software-rendering fallback.

The build fetches pinned glslang and links the shader translators into the core; players do not need those build tools. The harness uses RetroArch's bundled MoltenVK framework from `/Applications/RetroArch.app`; set `FERRIPAK_MOLTENVK` to use another framework path.

```sh
FERRIPAK_TARGET=macos-aarch64 JOBS=2 scripts/core/build.sh
FERRIPAK_TARGET=macos-aarch64 scripts/core/check.sh
# Optional installation; close RetroArch first.
FERRIPAK_TARGET=macos-aarch64 scripts/core/install.sh
```

The build produces `dist/macos-aarch64/ferripak_libretro.dylib` and its `.info` file. Mac packages are bytecode-only; Darwin AOT and broader game/frontend parity remain unverified. [0016](memory/adr/0016-macos-apple-silicon-target.md) records the renderer, proof and remaining gates. No signing or security settings need to be disabled for the locally built core.

### Install locations

Core installation copies the library and `.info` into RetroArch's configured folders, using `sudo` only for unwritable destinations. Configuration comes from `~/.config/retroarch/retroarch.cfg` on Linux or `~/Library/Application Support/RetroArch/config/retroarch.cfg` on Mac. Set `RETROARCH_CONFIG` to use another file.

## Release core binaries

Use `/release` to prepare or publish Ferripak Core binaries through GitHub Releases. The repository skill lives in [`skills/release/SKILL.md`](skills/release/SKILL.md), exposed to Copilot through `.github/skills`. It requires reviewed release notes, a clean and current `main` commit, native builds and headless checks on both target hosts, and verified archive checksums before publishing.

Each release contains `ferripak-core-VERSION-linux-aarch64.tar.gz`, `ferripak-core-VERSION-macos-aarch64.tar.gz` and `SHA256SUMS`. Each archive contains the target's core library and generated `.info`, plus any required redistribution notices. Games, RetroArch and the SDK are not bundled. The Mac core remains experimental; publishing its binary does not establish parity or notarization. Authoring the skill does not build or publish a release.

## Make and install a game

Use [WASM Cube](games/wasm-cube-ferripak/) as the minimal SDK example or [Snake 3D FX](games/snake-fx/) for raylib. A cartridge is a Rust `cdylib` that depends on `ferripak-sdk`, implements `ferripak::Game` and calls `ferripak::game!`. Add a new game to `games/Cargo.toml` so it uses the shared lockfile and release profile, including `panic = "abort"`.

Name its packaged files in the game's `Cargo.toml`:

```toml
[package.metadata.ferripak]
title = "WASM Cube"
```

raylib games also need a clang with the wasm32 target, such as Apple's `/usr/bin/clang` or a compiler selected with `CC`. The games toolchain includes `llvm-tools` for the WASM archiver. The first raylib build fetches the pinned library and WASI sysroot.

### Package

Pi AOT packaging needs Docker; the first run builds WAMR's `wamrc` image. It writes portable bytecode and a Cortex-A53 native package:

```sh
FERRIPAK_TARGET=linux-aarch64 scripts/games/package.sh games/wasm-cube-ferripak
# games/dist/linux-aarch64/WASM Cube.wasm and WASM Cube.aot
```

Mac packaging writes only `.wasm`:

```sh
FERRIPAK_TARGET=macos-aarch64 scripts/games/package.sh games/snake-fx
# games/dist/macos-aarch64/Snake 3D FX.wasm
```

Replace the game directory to package another cartridge. An optional final argument selects the output directory. Repackage affected games after SDK or raylib changes; rebuild `.aot` files after WAMR changes because they are tied to its version and target. Linux `.aot` files are not Mac packages.

### Install

Install the core first. Copy Pi packages to the Pi, then pass their copied paths to the installer, for example from the checkout root:

```sh
scripts/games/install.sh "WASM Cube.aot" "WASM Cube.wasm"
```

For a locally packaged Mac game:

```sh
FERRIPAK_TARGET=macos-aarch64 scripts/games/install.sh "games/dist/macos-aarch64/Snake 3D FX.wasm"
```

The installer keeps the existing `~/Games/rustro` content folder unless `FERRIPAK_GAMES` overrides it. It rebuilds **Ferripak.lpl**, with one entry per game and a preference for `.aot` when both formats exist. It does not move saves or delete old installations.

## Run in RetroArch

After installation, choose **Playlists > Ferripak**, pick a game and select **Run**. To launch a Mac package without installing it:

```sh
/Applications/RetroArch.app/Contents/MacOS/RetroArch -L "$PWD/dist/macos-aarch64/ferripak_libretro.dylib" "$PWD/games/dist/macos-aarch64/Snake 3D FX.wasm"
```

With RetroArch's default keyboard mapping, arrow keys steer Snake, X restarts and Right Shift cycles FX. For Ultra/4K, open **F1 > Core Options > Video** and select **Ultra (Desktop)** and **3840x2160** separately. Increasing only the window size does not raise rendering resolution. Defaults remain **Game Default** and **640x360**, with no automatic hardware detection; Ultra/4K is not a Pi 3 performance target.

## Upgrading from Rustro

Rebuild/reinstall Ferripak Core and run the game installer to create the Ferripak playlist using `ferripak_libretro.so` or `.dylib`. Existing cartridge files, titles, save formats and the default content folder stay compatible. Old cores and playlists are not removed automatically.

SDK source uses `ferripak-sdk`, `ferripak::` and `[package.metadata.ferripak]`. The underlying `rustro` WASM imports, `rustro_api_version` export and `rustro_*` Core Option keys remain stable. `RUSTRO_TARGET`, `RUSTRO_GAMES` and `RUSTRO_MOLTENVK` remain accepted aliases for `FERRIPAK_*`.

If RetroArch sorts options, saves or states into per-core folders, copy the existing `Rustro` data to `Ferripak Core` and verify it before removing anything. There is no automatic per-core data migration. [0017](memory/adr/0017-ferripak-product-naming.md) records the compatibility decision.

## Headless harness

Use the shared harness for scripted input, screenshots, reloads, timing, memory and audio accounting without opening a window. The core check exercises input colors, geometry, offscreen textures, audio, persistent saves, invalid memory/API calls and repeated loads. On the Pi's VC4, it also checks GPU-job counts.

```sh
# Pi
scripts/core/check.sh
# Mac
FERRIPAK_TARGET=macos-aarch64 scripts/core/check.sh

# Snake Ultra/4K: three loads, scripted input and a screenshot
harness/headless.sh dist/macos-aarch64/ferripak_libretro.dylib "games/dist/macos-aarch64/Snake 3D FX.wasm" --frames 600 --cycles 3 --hold RIGHT@5-7 --opt rustro_quality=ultra --opt rustro_resolution=3840x2160 --shot 20:.build/snake-ultra.ppm
```

The check always builds and plays the bytecode test cartridge. For Pi native coverage, build its AOT package on a Docker-equipped machine:

```sh
cargo build --release --target wasm32-unknown-unknown --target-dir .build/test-cart \
  --manifest-path scripts/core/helpers/test-cart/Cargo.toml
FERRIPAK_TARGET=linux-aarch64 scripts/games/helpers/aot.sh .build/test-cart/wasm32-unknown-unknown/release/test_cart.wasm \
  .build/aarch64-unknown-linux-gnu/test_cart.aot
```

Copy that `.aot` to the same `.build/aarch64-unknown-linux-gnu/test_cart.aot` path in the Pi checkout, then run `scripts/core/check.sh` there. A missing native test cartridge is reported as skipped, not native coverage.

Add `--paced` to a harness run to use the core's frame rate. Uncapped harness FPS is not windowed RetroArch FPS. See [all harness options and output fields](harness/README.md) and the [latest retained performance snapshot](memory/features/performance.md). The harness does not verify RetroArch's menus or window integration.

### Unit checks

```sh
cargo test -p ferripak-core -p ferripak-sdk
(cd games && cargo test -p snake-ecs -p slipstream-ecs -p slipstream-play)
```

Game workspace commands must run from `games/`; do not ask the root native workspace to build for WASM. Unit checks alone do not verify a renderer. To build just the SDK library, run `cargo build --release -p ferripak-sdk --target wasm32-unknown-unknown` from the root.
