# Agent guide

## Product guides

Read the relevant guide before changing how Ferripak behaves:

| Location | Contains |
| --- | --- |
| [FEATURES.md](FEATURES.md) | Feature inventory, UX rules and acceptance criteria |
| [ADR.md](ADR.md) | Architecture decisions and their trade-offs |

Document each capability or decision once. Use its Parity section for platform differences. Raspberry Pi 3 Linux ARM64 is implemented; macOS Apple Silicon has an experimental Vulkan/Metal backend, first proven with Snake 3D FX bytecode. Do not imply full platform parity. Update the guide in the same change as the behavior.

Use **Ferripak SDK**, **Ferripak Core** and future **Ferripak Station** as defined in [0017](memory/adr/0017-ferripak-product-naming.md). Station is not implemented. Legacy `rustro` cartridge imports, version export, option keys and installed content paths are compatibility IDs, not branding to replace.

## Repository layout

| Path | Contains |
| --- | --- |
| [`runtime/`](runtime/) | Native libretro core for WebAssembly games; Linux context setup is in `src/platform/` |
| [`sdk/`](sdk/) | Game-facing Rust API |
| [`raylib/`](raylib/) | raylib compiled into games, with Ferripak host bindings |
| [`scripts/`](scripts/) | Core and game commands, shared target selection and RetroArch paths |
| [`games/`](games/) | Ferripak Core cartridges and shared game code in a separate workspace |
| [`harness/`](harness/) | Headless frontend that plays any core without a display |
| [`vendor/`](vendor/) | Third-party headers, including `libretro.h` |
| [`memory/`](memory/) | ADR and feature records behind the root guides |

## Commands

Build, install, packaging and check commands live in the root [README](README.md), and run from the repository root. The shared harness is in [harness/README.md](harness/README.md); host setup lives in `harness/platform/`. Packaged runtimes go to `dist/<target>/`; packaged games go to `games/dist/<target>/`. The default target stays `linux-aarch64`; select `macos-aarch64` explicitly. Mac packaging is bytecode-only until Darwin AOT is verified. The `target/` folders are Cargo build output. Keep installed Ferripak names and save locations stable when changing source layout.

The Chromium implementation and browser/WASM-4 comparison games were removed. Their sources remain in Git history; measurements and old commands remain in [the historical POC](memory/chromium-poc.md), not current instructions.

## Local visual checks

Use the [headless harness](DEVELOPMENT.md#headless-harness) for game screenshots and rendering checks by default, including native 4K on macOS without a window. It does not verify RetroArch's menus or window integration. Ask for explicit permission before launching visible RetroArch, even for frontend checks, to avoid disrupting the user's workflow.
