# Play native games

`#play`

## Problem

Players want local games to run smoothly inside RetroArch, with a controller, sound and persistent progress, without starting a browser.

## Solution

Pick a cartridge from **Playlists > Ferripak**, or load a `.wasm` or matching `.aot` file with **Ferripak Core**. **Ferripak SDK** provides the game API and build/package workflow. RetroArch owns the window, controller, audio output and save files. The game runs inside WAMR and draws through the core's checked GPU API. **Ferripak Station** is a future kiosk/library interface, not an available launcher.

Games can use digital and analog RetroPad input, controller rumble, friendly Controls labels, the player's RetroArch username and language, 48 kHz stereo audio and up to 4 KB of save RAM. The drawing API offers buffers, shaders, uniforms, textures, framebuffers, blending, depth, culling and indexed draws. Games can use it through the SDK or through raylib compiled into the cartridge, rather than relying on a browser.

## Touchpoints

- [Build and install](../../DEVELOPMENT.md#build-and-install-the-core) and [package games](../../DEVELOPMENT.md#make-and-install-a-game).
- [Built-in game catalogue and controls](built-in-games.md) and [performance snapshot](performance.md).
- [Native runtime decision](../adr/0013-rustro-native-wasm-core.md), [raylib integration](../adr/0014-raylib-in-wasm-for-rustro-games.md) and [current layout](../adr/0015-flat-workspace-and-platform-targets.md).
- [Ferripak naming and compatibility](../adr/0017-ferripak-product-naming.md).
- Sources at `f1da99d`: `runtime/src/lib.rs` (`retro_load_game`, `retro_run`, `retro_reset`, `retro_unload_game`), `runtime/src/game.rs`, `runtime/src/options.rs`, `sdk/src/lib.rs` and `scripts/games/install.sh`.

## Rules

```text
Load
  Valid .wasm -> interpret in WAMR
  Matching .aot -> run ahead-of-time compiled code
  Invalid game or rejected graphics context -> report a reason through RetroArch
Play
  Input, audio and graphics -> use RetroArch, with no browser or network service
  Core Options -> expose quality, resolution, camera and rumble; games apply supported choices
  Graphics defaults -> Game Default quality and 640x360; no automatic hardware selection
  Internal Resolution -> render at 360p, 540p, 720p, 1080p, 1440p or native 3840x2160
  Snake FX Ultra -> rounded models, metallic lighting, soft contact shadows, blurred reflections and edge smoothing
  Snake FX Select -> cycle Low, Medium, High and Ultra locally without changing the saved Core Option
  Other presets -> preserve existing visuals; create Ultra models and shaders only after selecting Ultra
  Invalid game memory or host API use -> stop the game and show the reason
Session
  Frontend metadata probes -> preserve the running game's selected settings
  Frontend pause -> stop advancing the game until Resume
  Restart -> use the game's reset support or reload it
  Save RAM -> preserve up to 4 KB through RetroArch's save file
  Save states and rewind -> use the game's serialization support
  Close Content -> release the game and silence rumble
Compatibility
  Ferripak branding -> retain existing cartridge ABI, option keys, game titles and save formats
  Existing installations -> reinstall the renamed core and rebuild its playlist; do not delete old user data
  Source folder moves -> keep installed filenames, WASM imports and save locations stable
```

## Parity

Raspberry Pi 3 Linux ARM64 is implemented with GLES2 and bytecode/native game packages. Its established Snake FX performance target remains Low/Medium/High at 360p; desktop Ultra and 4K are explicit choices, not validated Pi presets.

macOS Apple Silicon has an experimental Vulkan backend over MoltenVK/Metal, running the same portable `.wasm` games. Snake 3D FX is the first playable proof in RetroArch and the headless harness, now including native 4K Ultra on an Apple M4 Max. Mac AOT, physical-controller checks and broader frontend/game parity remain unverified. The Mac frontend must use its `vulkan` video driver; there is no OpenGL or software fallback. [0016](../adr/0016-macos-apple-silicon-target.md) records the proof and remaining gates.

## FAQ

- **Does a game need the internet?** No. Game code and assets are packaged locally, and the host API has no browser or network service.
- **Can the native core load `.cgx` files?** No. Retired Chromium/WASM-4 examples are documented in the [archive](../chromium-poc.md), not shipped as current cartridges.
- **Does every game support every RetroArch option?** No. Games read and apply the options and serialization hooks they implement. Snake FX has a dedicated Ultra scene; Slipstream 3D currently treats Ultra as High.
- **Does Ultra enable 4K automatically?** No. Select Ultra and 3840x2160 separately in Quick Menu > Core Options > Video. Increasing only the window size does not increase rendering resolution.
- **Will folder cleanup erase saves?** Source-only moves leave installed content untouched. The Ferripak rebrand changes the core's name; see [upgrading from Rustro](../../DEVELOPMENT.md#upgrading-from-rustro) for per-core save/option folders.

## Acceptance criteria

- A valid native game shows its picture inside RetroArch and responds to its documented controls.
- An existing Rustro cartridge loads through Ferripak Core without recompilation.
- Sound goes through RetroArch, with no second player or browser process.
- Closing and reopening content leaves RetroArch usable and preserves the game's saved data.
- A stopped game reports why instead of terminating RetroArch.
- Selecting Ultra and 3840x2160 in Snake FX shows the detailed scene and a matching framebuffer-size label, rather than an enlarged 360p image.
- Changing Snake FX back to Low, Medium or High restores its original scene without changing the game rules.
- Inspecting core metadata while a game runs does not reset its selected quality or resolution.
- Rebuilding after a source-folder move produces a Pi core that can still load existing game packages.
