# Ferripak

Local gaming experience built on top of RetroArch with developer tools to create your own games using the WASM toolchain.
* **Ferripak SDK** builds portable WebAssembly game cartridges.
* **Ferripak Core** a RetroArch core through that runs WASM compiled games directly without a browser runtime.
* **Ferripak Station** is a future kiosk/library UI, not implemented yet.

Targets on Raspberry Pi 3 using OpenGL ES 2.0 and ahead-of-time compiled ARM games and also experimental Apple Silicon running the same `.wasm` games through Vulkan over MoltenVK/Metal.

## Documentation

* [DEVELOPMENT.md](DEVELOPMENT.md): Commands to build, package, run and check games and the core.
* [AGENTS.md](AGENTS.md): Repository layout and working rules for coding agents.
* [FEATURES.md](FEATURES.md): Feature inventory, player-facing behavior and acceptance criteria.
* [ADR.md](ADR.md): Architecture decisions, their rationale and trade-offs.