# Ferripak

Build a cartridge. Pick a game. Play offline.

**Ferripak SDK** builds portable WebAssembly game cartridges. **Ferripak Core** runs them in RetroArch through WAMR, with no browser. **Ferripak Station** is a future kiosk/library UI, not implemented yet. Raspberry Pi 3 uses OpenGL ES 2.0 and ahead-of-time compiled ARM games; the experimental Apple Silicon target runs the same `.wasm` games through Vulkan over MoltenVK/Metal.

The design, evidence and milestones are in [0013](memory/adr/0013-rustro-native-wasm-core.md). [`games/`](games/) contains only Ferripak Core cartridges and their shared code. The retired Chromium/WASM-4 comparison games and `.cgx` bundles remain in Git history; their measurements remain in the [historical POC](memory/chromium-poc.md).

Quick build, run and harness commands: [DEVELOPMENT.md](DEVELOPMENT.md). Product names and compatibility: [0017](memory/adr/0017-ferripak-product-naming.md).

## What works today

Milestone M3 plus raylib: games draw 3D on the GPU, play sound and keep saves. Pick them in RetroArch under Playlists, Ferripak:

- **Slipstream** (`games/slipstream-raylib`): anti-gravity circuit racer ported from Playbit's Slipstream: Salt Relay onto `bevy_ecs` (`games/shared/slipstream-ecs` and `slipstream-play`) and raylib, keeping the original 8 volumetric stacked-sprite ships, seamless materials, three procedural biomes (Ocean, Desert, Orbit), boost pads, weapons, minimap, hangar and podium. Left/Right steer, A or Up accelerates, B or Down brakes, X/Y/R fires weapons, Start pauses, and Select toggles chase/wide camera.
- **Slipstream 3D** (`games/slipstream-3d`): the same ECS race rules and controls with upgraded real 3D graphics: all 8 anti-gravity craft, start gantry, corner pylons, weapons, pickups and biome landmarks modeled in Blender (`games/slipstream-3d/blender/`), elevated 3D mag-lev viaducts, Fresnel/metallic shading, animated ocean waves, volumetric exhaust plumes and trails. Select cycles FX Low, Medium (bloom + energy fences) and High (half-res bloom).
- **Snake 3D** (`games/snake-ferripak`): the D-pad steers, each pill changes the scene's colors and chirps, and A restarts. The best score survives reloads. It runs a steady 60 fps in RetroArch on a Pi 3. Its renderer is hand-written and stays as the reference.
- **Snake 3D raylib** (`games/snake-raylib`): the same game drawn with raylib, in half the code.
- **Snake 3D FX** (`games/snake-fx`): the same game with lighting, fog, bloom, a floor reflection and particles. SELECT cycles Low, Medium, High and the new [desktop Ultra scene](memory/features/native-games.md). The original three presets hold 60 fps at 360p in RetroArch on a Pi 3.
- **WASM Cube** (`games/wasm-cube-ferripak`): a lit, spinning cube. The D-pad moves it and A makes it pulse.

A `.aot` file runs as native code, and a plain `.wasm` runs in WAMR's interpreter, 2-3x slower on heavy logic. Games read the RetroPad (digital buttons plus analog sticks and triggers), drive controller rumble, register friendly Controls labels, read RetroArch Core Options (Graphics Quality, Internal Resolution from 360p to 4K, Camera View and Controller Rumble), read the player's RetroArch username and language, support Quick Menu Restart, Save States and Rewind, log, play 48 kHz stereo audio, keep 4 KB of save data and draw through a WebGL 1-like API: buffers, shaders, uniforms, textures, framebuffers, blending, depth test, culling and indexed draws. Games can draw with [raylib](https://www.raylib.com) compiled into their `.wasm`, which is how we chose to give them meshes, materials and text ([0014](memory/adr/0014-raylib-in-wasm-for-rustro-games.md)).

If a game crashes or misuses the API, for example by reading outside its memory or passing a buffer where a program belongs, the core stops it and shows "The game stopped" with the reason. RetroArch keeps running.

## Where things live

Run every command below from the repository root.

- `runtime/src/lib.rs`: RetroArch lifecycle, input (digital + analog), rumble, descriptors, save states, reset and drawing.
- `runtime/src/options.rs`: RetroArch Quick Menu Core Options (V2 with legacy fallback) and live resolution updates.
- `runtime/src/game.rs`: one running game, optional soft/hard reset and save-state envelope. `host.rs` holds the functions games import, and `wamr.rs` the WAMR C functions the core calls.
- `runtime/src/gpu.rs`: the game's GPU handles and the checks on every graphics call.
- `runtime/src/libretro.rs`, `runtime/src/gl.rs`: the small slices of the libretro and GLES 2.0 APIs the core uses.
- `runtime/src/platform/`: Linux GLES 2.0 setup, Mac Vulkan setup and the Mac-only graphics/shader compatibility layer. Game APIs and validation stay shared.
- `sdk/`: the Rust crate games use (`ferripak`): the `game!` macro, input, `audio`, `save`, `gpu`, `math::Mat4` and `mesh` (cube and sphere).
- `raylib/`: raylib 6.2 built for wasm32 inside a game. `c/gl.c` maps raylib's GL calls onto the host API, `c/platform.c` stands in for its window code, and `src/lib.rs` is the Rust FFI.
- `ferripak_libretro.info`: the name, file types and requirements RetroArch shows.
- `scripts/core/`: build, install and check the core. `helpers/test-cart/` is the test game.
- `scripts/games/`: package and install games. `helpers/aot.sh` compiles a `.wasm` to native code.
- `scripts/helpers/`: shared target selection and RetroArch path lookup, with no Chromium dependency.
- `harness/`: shared libretro runner; platform backends own GLES or Vulkan graphics, readback and native memory reporting.
- Root `Cargo.toml`: the runtime, SDK and raylib workspace. `games/` keeps its own workspace, lockfile and toolchain.
- `target/` and `games/target/`: Cargo's intermediate build output, not the packaged files.
- `dist/<target>/`: packaged runtime; `games/dist/<target>/`: packaged games.

## Build and install (Raspberry Pi)

`FERRIPAK_TARGET` defaults to `linux-aarch64` for the Raspberry Pi 3, using Rust's `aarch64-unknown-linux-gnu` target. Unknown targets fail explicitly. [0015](memory/adr/0015-flat-workspace-and-platform-targets.md) records the workspace separation; [0016](memory/adr/0016-macos-apple-silicon-target.md) records the experimental Mac renderer and remaining parity gates.

Needs CMake, a C compiler and Rust through [rustup](https://rustup.rs). `rust-toolchain.toml` pins 1.96.0, because 1.97.1's compiler crashes on the Pi 3. If 1.96.0 was installed before, add the game target with `rustup target add wasm32-unknown-unknown`.

```sh
source ~/.cargo/env
JOBS=2 scripts/core/build.sh   # JOBS=2 on a Raspberry Pi 3
scripts/core/check.sh          # needs libegl-dev, libgles-dev and libgbm-dev
scripts/core/install.sh        # close RetroArch first
```

The first build downloads WAMR 2.4.6 into `.build/` and compiles its runtime, about 77 s on a Pi 3. Later builds take seconds. WAMR's native build is isolated in `.build/aarch64-unknown-linux-gnu/wamr-build/`. The build writes `dist/linux-aarch64/ferripak_libretro.so` and its `.info` file. Install copies both into the core and info folders named in `retroarch.cfg`, using `sudo` only when needed. See [upgrading from Rustro](#upgrading-from-rustro) for existing installations.

## Build and run (experimental macOS)

Apple Silicon only. Install native RetroArch and select **Settings > Drivers > Video > vulkan**, then restart it. Apple's OpenGL and software rendering are not fallbacks. The core uses RetroArch's Vulkan device; the headless harness loads the MoltenVK framework bundled in `/Applications/RetroArch.app` (override its path with `FERRIPAK_MOLTENVK`).

Needs Xcode Command Line Tools, Rust and Homebrew's `cmake`, `vulkan-headers` and `spirv-cross`. The build downloads and statically builds pinned glslang 16.6.0; shader tools are not needed on the player's machine. This proof used SPIRV-Cross 1.4.363.0.

```sh
FERRIPAK_TARGET=macos-aarch64 JOBS=2 scripts/core/build.sh
FERRIPAK_TARGET=macos-aarch64 scripts/games/package.sh games/snake-fx
FERRIPAK_TARGET=macos-aarch64 scripts/core/check.sh
/Applications/RetroArch.app/Contents/MacOS/RetroArch \
  -L "$PWD/dist/macos-aarch64/ferripak_libretro.dylib" \
  "$PWD/games/dist/macos-aarch64/Snake 3D FX.wasm"
```

The D-pad or arrow keys start and steer Snake; RetroPad A restarts it, and Select cycles FX quality. Pi and Mac use the same game sources, shaders, SDK and raylib. Mac packaging currently produces `.wasm` only: Darwin AOT is not verified, and Linux `.aot` files are not Mac packages.

For the desktop showcase, open **Quick Menu > Core Options > Video**, set **Graphics Quality** to **Ultra (Desktop)** and **Internal Resolution** to **3840x2160 (4K - Desktop)**. These are independent choices: 4K changes actual rendering resolution, not just window size. Defaults remain **Game Default** and **640x360**; there is no automatic hardware detection. Ultra/4K is not a Pi 3 performance target.

Optional installation uses `FERRIPAK_TARGET=macos-aarch64 scripts/core/install.sh`, then `FERRIPAK_TARGET=macos-aarch64 scripts/games/install.sh "games/dist/macos-aarch64/Snake 3D FX.wasm"`. Paths come from `~/Library/Application Support/RetroArch/config/retroarch.cfg`, or `RETROARCH_CONFIG`. No signing or security settings need to be disabled for the locally built core.

Snake 3D FX has been captured upright in standalone RetroArch, including High-quality bloom/reflection and the Ultra scene rendered at native 3840x2160. The harness covers input, non-silent audio, saves, traps and repeated loads. Broader Mac parity, including AOT, physical-controller checks, pause/reset/save-state journeys and Slipstream 3D, remains unverified. See [0016's proof record](memory/adr/0016-macos-apple-silicon-target.md#initial-proof).

## Make and install a game

A game is a Rust crate that depends on `ferripak-sdk` and calls `ferripak::game!`. Name it in its `Cargo.toml`:

```toml
[package.metadata.ferripak]
title = "WASM Cube"
```

Package it on a Mac with Docker. The first run builds WAMR's `wamrc` compiler into an image.

```sh
scripts/games/package.sh games/wasm-cube-ferripak   # writes games/dist/linux-aarch64/WASM Cube.wasm and .aot
```

raylib games also need a clang that targets wasm32 (Apple's `/usr/bin/clang` does, or set `CC`) and rustup's `llvm-tools`, which `games/rust-toolchain.toml` installs. Their first build runs `scripts/games/helpers/fetch-raylib.sh`, which downloads the pinned raylib and WASI sysroot into `.build/`.

Copy both files to the Pi, then install them:

```sh
scripts/games/install.sh "WASM Cube.aot" "WASM Cube.wasm"   # keeps ~/Games/rustro, set FERRIPAK_GAMES to change
```

Install rebuilds RetroArch's Ferripak playlist, one entry per game, preferring the `.aot`. The `.aot` only loads in the WAMR version it was built with, so repackage games after bumping WAMR.

## Upgrading from Rustro

Rebuild/reinstall **Ferripak Core** and run the game installer to create the **Ferripak** playlist using `ferripak_libretro.so` or `.dylib`. Existing cartridge files still work; their titles, save formats and default `~/Games/rustro` content folder stay unchanged. Old core installations and playlists are not removed automatically.

SDK source now uses `ferripak-sdk`, `ferripak::` and `[package.metadata.ferripak]`. The underlying `rustro` WASM import module, `rustro_api_version` export and `rustro_*` Core Option keys stay stable for compatibility. `RUSTRO_TARGET`, `RUSTRO_GAMES` and `RUSTRO_MOLTENVK` remain accepted aliases for `FERRIPAK_*`.

If RetroArch keeps options, saves or states in per-core folders, copy the existing `Rustro` data to `Ferripak Core` and verify it before removing anything. The core's display name changed; there is no automatic per-core data migration.

## Check without a display

`scripts/core/check.sh` plays the test cart through the [shared headless harness](harness/README.md) on the GPU, with no screen. It loads and unloads the game twice, holds each D-pad direction, reads the centre pixel and fails if a color is wrong. It also makes the cart crash and expects the core to stop it. It prints the GL version, startup time, uncapped frame rate and memory. Run it from the repository root, so rustup picks the pinned toolchain.

Holding B draws a magenta square through the full GPU path, and holding L2 draws a cyan texture rendered off screen. Seven misuse buttons must each stop the game with its reason. It also checks the cart's tone, that saves persist across loads, and that a frame takes at most 2 GPU jobs on the Pi: one for the game and one for the RetroArch-like present.

It always plays the `.wasm`. To also check native code, compile the cart on a Mac and copy it to the Pi's `.build/aarch64-unknown-linux-gnu/` folder:

```sh
cargo build --release --target wasm32-unknown-unknown --target-dir .build/test-cart \
  --manifest-path scripts/core/helpers/test-cart/Cargo.toml
scripts/games/helpers/aot.sh .build/test-cart/wasm32-unknown-unknown/release/test_cart.wasm \
  .build/aarch64-unknown-linux-gnu/test_cart.aot
```

The core, SDK and game-rules unit tests run on the Mac without graphics: `cargo test -p ferripak-core -p ferripak-sdk` from the repository root, and `cargo test -p snake-ecs -p slipstream-ecs -p slipstream-play` from `games/`. These unit tests alone do not verify the Mac renderer.

## Results on a Raspberry Pi 3

Headless, uncapped, 3 loads of 600 frames each, including a RetroArch-like present of every frame:

| Game | Frames per second | Ready after load | Memory |
| --- | --- | --- | --- |
| Test cart `.wasm` | 61 | 99 ms, then 32 ms | 70 MB PSS, 81 MB peak |
| Test cart `.aot` | 136-149 | 77 ms, then 18-23 ms | 70 MB PSS, 81 MB peak |
| WASM Cube `.wasm` | 164-172 | 99 ms, then 36-53 ms | 71 MB PSS, 82 MB peak |
| WASM Cube `.aot` | 170-173 | 95 ms, then 30-45 ms | 71 MB PSS, 82 MB peak |
| Snake 3D `.wasm` | 136-145 | 221 ms, then 150-171 ms | 74 MB PSS, 85 MB peak |
| Snake 3D `.aot` | 148-156 | 115 ms, then 54-69 ms | 75 MB PSS, 85 MB peak |

The test cart computes a Mandelbrot every frame, so native code is about 2.4x faster there. The cube's and Snake's frames are mostly GPU work, so both formats run alike. Memory levels off after the third load. Input shows on the frame it's held. In RetroArch, Snake holds 60 fps with 2 GPU jobs per frame. The Chromium version of WASM Cube runs 25 fps, takes 7.4 s to start and uses 609 MiB.

The raylib games, as `.aot` over 600 frames in a later run: Snake 3D raylib 138 fps against Snake 3D's 147-154 in the same run, and Snake 3D FX 68.7 (High), 79.0 (Medium) and 108.3 fps (Low). The full comparison is in [0014](memory/adr/0014-raylib-in-wasm-for-rustro-games.md#measurements).

The Slipstream racers, as `.aot` over 600 frames headless on the same Pi 3 (including the one-time track build, 2 GPU jobs/frame without bloom, 85-87 MB peak, ~450 ms first ready and ~200-230 ms on reload): Slipstream (8 ships) 56.7-58.8 fps (~60 fps steady state); Slipstream 3D (8 ships) 57.3-57.5 fps on FX Low (73.3 fps solo), 47.7 fps on FX Medium (bloom + energy fences) and 42.3 fps on FX High (half-res bloom).
