# Keep one flat native workspace with target-specific host setup

**Status:** Accepted

The layout decision remains in force. [0017](0017-ferripak-product-naming.md) replaces its naming constraints while retaining the cartridge ABI and data compatibility rules. Browser/WASM-4 comparison sources and bundles were subsequently removed from the current tree; their measurements remain in [the archive](../chromium-poc.md). The pre-publication Git history is not included in this repository.

## Context

The native Rustro runtime from [0013](0013-rustro-native-wasm-core.md), with raylib inside games from [0014](0014-raylib-in-wasm-for-rustro-games.md), replaced the Chromium POC on the Raspberry Pi 3. Keeping two engine wrappers obscured the active code and left Rustro's installers dependent on a helper inside the retired Chromium tree.

The next platform is macOS Apple Silicon. It needs its own graphics compatibility work, not a duplicate engine or a premature claim of support.

## Decision

- Remove `cartidgex/`. Preserve its measurements in [the historical POC](../chromium-poc.md), and keep historical ADRs and feature records clearly labeled.
- Flatten `rustro/` into the repository root. Rename its inner `core/` to `runtime/`; keep `sdk/`, `raylib/`, scripts, metadata, lockfile and toolchain beside it. Games retain their separate workspace and toolchain.
- Keep game rules, host APIs, input, audio, saves, resource validation and GLES drawing shared. Isolate the existing context request in `runtime/src/platform/linux.rs`.
- Keep harness controls, captures, pacing and frame submission shared. Move EGL/GBM, GL lookup, `/proc` metrics and VC4 counters to `harness/platform/linux.c`.
- Select the current target through `RUSTRO_TARGET=linux-aarch64`, the default. Core build, install and checks require a Linux ARM64 host; packaging can still run on the Mac.
- Write core packages under `dist/linux-aarch64/` and game packages under `games/dist/linux-aarch64/`. Cargo's `target/` directories remain intermediate build output. Build WAMR in `.build/aarch64-unknown-linux-gnu/wamr-build/`, matching Cargo's target so a future Mac build cannot reuse the Pi library accidentally.
- Keep Rustro crate names, WASM imports, Core Option keys, installed core filenames, playlists and game/save locations unchanged.

## Consequences

- The Pi build remains the only supported runtime target. No macOS backend, placeholder target or duplicate source tree is added.
- Root commands no longer depend on Chromium files. The shared RetroArch configuration helper lives in `scripts/helpers/`.
- A future platform adds a backend and target selection without copying the runtime, SDK, raylib or games.
- `.wasm` remains portable. `.aot` and native runtime libraries belong to their build target and WAMR version.
- Browser and WASM-4 comparison games remain as historical sources; removing or regrouping those experiments is separate work. The native core does not load `.cgx`.
- Explicit custom output directories remain supported. Default packaged output moves from `rustro/dist/` to `dist/linux-aarch64/` for the runtime and `games/dist/linux-aarch64/` for games.

## Parity

Raspberry Pi 3 on Linux ARM64 is implemented with the existing GLES 2.0 path. macOS Apple Silicon is planned and must first prove graphics compatibility in RetroArch and the harness. Other desktop architectures are not supported runtime targets.
