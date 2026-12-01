# Name the platform Ferripak

**Status:** Accepted

## Context

The native runtime was called Rustro after replacing the Cartidgex Chromium experiment. The platform now includes a game SDK, packaging commands and a RetroArch core, with a possible player-facing station interface later.

The name should connect developer tools with local, cartridge-like games without tying the platform to a programming language or old graphics. Ferripak is the chosen spelling. This decision replaces the Rustro branding used in [0013](0013-rustro-native-wasm-core.md) and the naming constraints of [0015](0015-flat-workspace-and-platform-targets.md), not their runtime architecture or workspace layout.

## Decision

| Name | Scope |
| --- | --- |
| **Ferripak** | The platform: local, offline game cartridges and the tools to build and play them |
| **Ferripak SDK** | The game-facing Rust API, raylib bindings and game build/package workflow |
| **Ferripak Core** | The native Rust libretro core that runs cartridges inside RetroArch through WAMR |
| **Ferripak Station** | A future kiosk/library interface for picking and launching games; not implemented |

- Call the games **cartridges**. Keep the existing `.wasm` and target-specific `.aot` formats; this does not introduce a new archive or restore `.cgx`.
- Use `ferripak-sdk` as the SDK package and `ferripak` as its Rust import. Use `ferripak-core` for the runtime package, `ferripak_libretro` for its library and `ferripak-raylib` for the raylib package. Keep `raylib` as that crate's import.
- Use `[package.metadata.ferripak]` for cartridge titles, `FERRIPAK_*` for command configuration and **Ferripak** for the playlist. Build/package scripts retain their existing locations.
- The SDK workflow uses Rust's WASM compiler and WAMR's existing AOT compiler. Ferripak is not a new compiler implementation.
- Keep Station as a product direction, not a working feature. This rename does not replace RetroArch's menu or add kiosk code.

### Compatibility boundary

Rebrand source APIs, internal symbols, logs, metadata, native library filenames and current guides. Preserve serialized identifiers where renaming them would break installed games or stored data:

- WASM imports remain in the `rustro` module, and the version export remains `rustro_api_version`, with API version 1. New SDK source uses Ferripak names but emits the existing ABI. Already-built `.wasm` and matching `.aot` cartridges do not need rebuilding solely for the brand change.
- Core Option keys remain `rustro_quality`, `rustro_resolution`, `rustro_camera` and `rustro_rumble`. The menus retain their normal human-readable labels.
- Keep game titles, content filenames, save-state formats and the default installed content directory `~/Games/rustro`. Accept `RUSTRO_TARGET`, `RUSTRO_GAMES`, `RUSTRO_MOLTENVK` and legacy cartridge title metadata as compatibility aliases; document the new names first.
- The new native core filename requires reinstalling the core and regenerating its playlist. Do not remove old installations, rewrite user configuration or move saves automatically.
- RetroArch configurations that sort options, saves or states by core name may need their old `Rustro` directory copied to `Ferripak Core`. Keep the old data until the new selection is verified.
- Keep historical ADR filenames, measured evidence and retired Chromium sources under their original names. Do not rewrite history or rename the user's repository checkout.

## Consequences

- One name covers making games, running them and a potential future living-room interface.
- Developers must update source dependencies and imports when adopting the renamed SDK; the emitted cartridge ABI stays compatible.
- Some low-level identifiers intentionally retain the old name. They are compatibility contracts, not unfinished branding.
- Existing core installations and per-core RetroArch configuration are not silently migrated. [DEVELOPMENT](../../DEVELOPMENT.md#upgrading-from-rustro) explains the upgrade boundary.
- Naming and package publication availability have not been formally cleared by this decision.

## Parity

The same naming and compatibility rules apply to both targets. Raspberry Pi 3 remains Linux ARM64/GLES2 with bytecode and AOT cartridges. Apple Silicon remains experimental Vulkan/Metal with bytecode-only packaging. The new name does not imply full platform parity or implemented Ferripak Station support.
