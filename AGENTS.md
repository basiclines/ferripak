# Agent guide

## Product guides

Read the relevant guide before changing how Ferripak behaves:

| Location | Contains |
| --- | --- |
| [FEATURES.md](FEATURES.md) | Feature inventory, UX rules and acceptance criteria |
| [ADR.md](ADR.md) | Architecture decisions and their trade-offs |
| [DEVELOPMENT.md](DEVELOPMENT.md) | Setup, build, packaging, installation and check commands |

Document each capability or decision once. Use its Parity section for platform differences. Raspberry Pi 3 Linux ARM64 is implemented; macOS Apple Silicon has an experimental Vulkan/Metal backend, first proven with Snake 3D FX bytecode. Do not imply full platform parity. Update the guide in the same change as the behavior.

Keep the README as an introduction and guide index. Put operating instructions in DEVELOPMENT, agent-facing code navigation here, game descriptions in [Built-in games](memory/features/built-in-games.md), and the latest measurements in [Performance snapshot](memory/features/performance.md). Preserve decision rationale and earlier evidence in ADRs or the indexed historical archive.

Use **Ferripak SDK**, **Ferripak Core** and future **Ferripak Station** as defined in [0017](memory/adr/0017-ferripak-product-naming.md). Station is not implemented. Legacy `rustro` cartridge imports, version export, option keys and installed content paths are compatibility IDs, not branding to replace.

## Repository layout

| Path | Contains |
| --- | --- |
| [`runtime/`](runtime/) | Native libretro core for WebAssembly games; Linux context setup is in `src/platform/` |
| [`sdk/`](sdk/) | Game-facing Rust API |
| [`raylib/`](raylib/) | raylib compiled into games, with Ferripak host bindings |
| [`scripts/`](scripts/) | Core and game commands, shared target selection and RetroArch paths |
| [`skills/`](skills/) | Repository agent skills, exposed through `.github/skills`; `/release` prepares and publishes core binaries |
| [`games/`](games/) | Ferripak Core cartridges and shared game code in a separate workspace |
| [`harness/`](harness/) | Headless frontend that plays any core without a display |
| [`vendor/`](vendor/) | Third-party headers, including `libretro.h` |
| [`memory/`](memory/) | ADR and feature records behind the root guides |

### Code entry points

| Path | Contains |
| --- | --- |
| [`runtime/src/lib.rs`](runtime/src/lib.rs) | Libretro lifecycle, input, rumble, descriptors, saves, reset and frame delivery |
| [`runtime/src/options.rs`](runtime/src/options.rs) | Core Options and live resolution changes |
| [`runtime/src/game.rs`](runtime/src/game.rs) | One running game, reset and the save-state envelope |
| [`runtime/src/host.rs`](runtime/src/host.rs), [`gpu.rs`](runtime/src/gpu.rs) | Game imports and checked graphics handles |
| [`runtime/src/wamr.rs`](runtime/src/wamr.rs), [`libretro.rs`](runtime/src/libretro.rs), [`gl.rs`](runtime/src/gl.rs) | Runtime and frontend FFI, shared drawing function table |
| [`runtime/src/platform/`](runtime/src/platform/) | Linux GLES context and Mac Vulkan/shader compatibility code |
| [`sdk/src/`](sdk/src/) | Game macro, input, audio, saves, GPU, math and meshes |
| [`raylib/c/`](raylib/c/) | Game-side GL imports and the replacement window/platform layer |
| [`scripts/core/helpers/test-cart/`](scripts/core/helpers/test-cart/) | GPU, input, audio, persistence and trap integration cartridge |
| [`games/shared/`](games/shared/) | Shared Snake and Slipstream rules and play loops |

## Commands

Follow [DEVELOPMENT.md](DEVELOPMENT.md) for commands, target selection and prerequisites. Root `Cargo.toml` owns the native runtime, SDK and raylib; `games/` is a separate workspace with its own lockfile and toolchain. Run direct game Cargo commands from `games/`, not the native root workspace.

The shared harness is in [harness/README.md](harness/README.md); host setup lives in `harness/platform/`. Packaged runtimes go to `dist/<target>/`; packaged games go to `games/dist/<target>/`. Cargo writes intermediates to `target/` and `games/target/`; `.build/` holds fetched dependencies and native helpers. These are not installed game files. Keep installed Ferripak names and save locations stable when changing source layout.

The Chromium implementation and browser/WASM-4 comparison games were removed. [ADR.md](ADR.md#historical-evidence) indexes their archive. Its old commands and pre-publication revision IDs are historical evidence, not current operating instructions or a promise that those sources exist in this repository's fresh Git history.

## Local visual checks

Use the [headless harness](DEVELOPMENT.md#headless-harness) for game screenshots and rendering checks by default, including native 4K on macOS without a window. It does not verify RetroArch's menus or window integration. Ask for explicit permission before launching visible RetroArch, even for frontend checks, to avoid disrupting the user's workflow.
