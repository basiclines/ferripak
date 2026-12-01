# Add a Metal-backed macOS target without changing games

**Status:** Accepted

## Context

Rustro runs on Raspberry Pi 3 Linux ARM64. [0015](0015-flat-workspace-and-platform-targets.md) flattened the workspace and separated Linux host setup without changing game behavior. The next target is native macOS Apple Silicon, running the same games and covered by the same harness checks.

Apple has deprecated OpenGL. The initial proposal used desktop OpenGL as a stepping stone; the revised direction is to invest in a Metal-backed path from the start while leaving the Pi renderer intact.

RetroArch provides a native Apple Silicon application with a Vulkan video driver. Libretro exposes a Vulkan hardware-rendering interface, but no equivalent native Metal interface for cores. MoltenVK implements Vulkan over Metal, giving the proposed renderer a standard way to hand GPU-rendered frames to RetroArch without using Apple's OpenGL.

The first implementation runs unchanged Snake 3D FX bytecode in both macOS RetroArch and the headless harness. This is an experimental proof, not full platform parity. Existing gameplay requirements remain in [Native WebAssembly games](../features/native-games.md).

## Decision

### One SDK and runtime, platform-specific renderers

Keep game sources, the SDK, raylib inside the game, WASM execution, input, audio, saves and Core Options shared. Select the renderer with the native build target, not a player-facing renderer option.

Put a renderer boundary behind the existing `rustro` drawing imports:

- The shared host continues to validate game memory, handles, resource kinds and supported operations before dispatch.
- Each backend implements the same drawing contract using its native resources. Games never receive native GL names, Vulkan handles or Metal objects.
- Preserve the current drawing imports and shader language so existing `.wasm` files can run unchanged. Do not fork the SDK, raylib shim or games by host platform.
- Keep the Linux backend close to its current GL implementation. Do not add a translation dependency, frame copy or new per-frame command transport to the Pi just to support the Mac.
- Introduce only the boundary needed by these two backends, not a general-purpose graphics framework.

The host-specific API choices are recorded in Parity. The Pi remains the reference for the shared feature baseline.

### Metal-backed rendering through libretro Vulkan

Use RetroArch's `vulkan` driver and the libretro Vulkan hardware interface for the Mac proof. MoltenVK supplies the underlying Metal execution. This is a Metal-backed Vulkan renderer, not a direct Metal libretro interface.

- Request the Vulkan hardware context and obtain the negotiated device, queue and function lookup from the frontend. Do not assume a separately loaded Vulkan/MoltenVK instance can share its resources with RetroArch.
- Render into core-owned Vulkan images compatible with the frontend's device, then submit them through `retro_hw_render_interface_vulkan`. Respect its image-layout, synchronization and resource-lifetime rules.
- RetroArch owns the application window and final presentation. The core must not open a second window or present its own swapchain.
- Keep normal frame delivery on the GPU. Reading pixels back to the CPU and submitting them as software frames does not prove this architecture.
- If the required driver, interface or features are unavailable, fail visibly with an actionable message. Do not silently fall back to Apple's OpenGL or software rendering.

`runtime/src/platform/` owns host setup and context negotiation; renderer code owns drawing and GPU resources. Adding a different context request to `macos.rs` alone is not sufficient.

### Preserve the existing graphics contract

The SDK and raylib shim currently submit GLES2-style state and GLSL ES 1.00 sources. Vulkan does not execute those calls or shaders directly. The Mac backend must implement the supported state semantics and translate shaders into Vulkan-compatible SPIR-V, which MoltenVK converts for Metal.

The proof must cover attribute and uniform bindings, samplers, texture formats, offscreen render targets, depth, blending, winding and image orientation. Passing one triangle is only the first checkpoint, not evidence that raylib or Slipstream 3D is compatible.

Use an established shader compiler/translator rather than string replacements or game-specific shader copies. The proof uses pinned glslang 16.6.0 and SPIRV-Cross (tested with 1.4.363.0), statically linked into the Mac core. It validates/links GLSL ES, converts the compiler's AST to intermediate SPIR-V, emits modern GLSL through SPIRV-Cross, then compiles Vulkan SPIR-V. A wrapper around the generated vertex entry point converts GL's depth range to Vulkan's; original game shader strings are not edited. Reflect uniform layouts and sampler/attribute bindings. Cache compatible pipelines per program rather than compiling per draw. Surface shader errors with useful diagnostics.

The Mac compatibility implementation sits behind the shared `Gl` function table, preserving the existing handle checks and direct host calls. The Linux backend continues to resolve real GLES functions and does not compile or link the translator. Frame-local uploads, descriptors and retained resources are reused only after the frontend's sync-index wait. An on-GPU vertical blit converts the final GL-oriented target into the top-left image expected by Vulkan frontends; intermediate game textures keep their original orientation. Normal delivery has no CPU readback.

The compatibility target is Rustro's existing API, not an arbitrary OpenGL ES implementation. A higher Mac-only game API tier is outside initial support. Do not raise the Pi's GLES requirements to accommodate the new backend.

### Portable games, target-specific native packages

Build the same game sources into portable `.wasm`. Package `.aot` separately for each target using the matching WAMR version and verified target/ABI configuration. Preserve game assets, WASM imports, Core Option keys, playlist labels and save-file identities. Cross-platform save-state portability is not part of initial support.

- Build the pinned WAMR runtime for each native target, with interpreter and AOT loading enabled, runtime JIT disabled and the existing feature baseline, including SIMD being off.
- Prove bytecode execution before native AOT. Do not reuse Linux Docker compiler flags merely because both hosts are ARM64; verify the pinned compiler's target/ABI behavior.
- Extend the existing scripts and target selector, preserving custom output-directory arguments. Keep Cargo caches in `target/` directories and WAMR builds in `.build/<rust-target>/wamr-build/`.
- Resolve installation paths from the host's RetroArch configuration rather than copying Linux defaults. Determine actual dependency and signing requirements without disabling macOS security controls.

### One harness, two graphics hosts

Keep scripted controls, Core Options, capture requests, pacing, reload loops, pixel assertions and audio accounting shared. Platform backends provide the graphics context/interface, frame presentation or capture, and native measurements.

The current `harness/headless.c` still contains GLES presentation and readback. Move those API-specific operations behind the harness graphics boundary; adding a Mac context creator alone would leave the runner tied to GL.

The Mac harness must host the same Vulkan libretro path on MoltenVK without opening a visible window. It must not bypass the Vulkan image-submission contract or test a separate direct Metal renderer. Pixel readback is allowed for captures and assertions, not as the normal RetroArch delivery path.

Report the actual graphics implementation so a software renderer cannot pass unnoticed. Keep capture/readback costs distinct from normal frame timing. Native memory measures are not interchangeable; label them honestly.

### Proof before broader implementation

1. Establish Vulkan device negotiation, GPU image handoff, capture and clean teardown in real standalone macOS RetroArch and the headless harness.
2. Run one unchanged WASM graphics probe through the proposed renderer. Include GLSL ES translation, scripted input and audio, then exercise the remaining existing drawing contract before claiming game compatibility.
3. Compile and load a separate Mac `.aot`. Exercise existing shared checks, repeated loads, reset, pause/resume and exit, including visible errors for invalid content.
4. Play Mac-packaged builds of unchanged Snake and Slipstream 3D sources. Exercise supported Core Options, controller behavior, save RAM and game serialization in the frontend. Inspect captures and record startup, frame time, memory and audio behavior.
5. Recheck the Pi after shared-code changes without replacing its installed core or games as a side effect of Mac work.

Keep macOS labeled experimental until the broader parity gates pass. Record the tested hardware, macOS, RetroArch and graphics-library versions before advertising support. If the proof exposes unsupported frontend integration or a larger compatibility requirement, revise this record before expanding implementation; do not substitute an OpenGL fallback.

## Alternatives

- **Apple OpenGL first:** superseded by this Metal-backed direction. It could shorten the first port, but invests in a deprecated API and postpones the renderer boundary now required.
- **A second engine or Mac-specific game copies:** rejected because fixes, shaders and behavior would drift.
- **Restore the Chromium path:** rejected; it brings back the runtime overhead that [0013](0013-rustro-native-wasm-core.md) removed.
- **Direct Metal renderer:** not selected for stock RetroArch because libretro has no native Metal hardware interface. It would need a separate frame-handoff solution or frontend changes; MoltenVK instead uses the existing Vulkan contract.
- **ANGLE's Metal backend:** can translate GLES and its shaders without a browser, but does not by itself provide a standard GPU handoff to RetroArch. It remains an alternative to reconsider if the proposed compatibility layer proves unsuitable, not an assumed drop-in dependency.

## Consequences

- Developers can eventually play and inspect the same games locally without a Pi, while the Pi keeps its constrained GLES 2.0 baseline.
- The Mac targets Metal from the start without requiring direct Metal support in libretro or relying on Apple's deprecated OpenGL.
- This is a renderer port, not just a context switch. Vulkan resource/state handling and shader translation add implementation, dependency, packaging and startup costs that the proof must measure.
- Preserving one game ABI requires matching drawing behavior across backends. Hardware output need not be byte-identical, but visual differences and unsupported operations must not be hidden.
- Two targets require two real graphics paths to validate. A Mac unit-test pass, successful shader compilation or an ARM64 binary alone does not establish support.
- Packaging must distinguish native targets even when game titles match. Existing installed names and saves must not change with source layout.

## Parity

| Target | Rust target | Runtime package | Game packages |
| --- | --- | --- | --- |
| `linux-aarch64` | `aarch64-unknown-linux-gnu` | `dist/linux-aarch64/rustro_libretro.so` | `games/dist/linux-aarch64/` |
| `macos-aarch64` | `aarch64-apple-darwin` | `dist/macos-aarch64/rustro_libretro.dylib` | `games/dist/macos-aarch64/` |

**Raspberry Pi 3:** implemented, using Linux ARM64, GLES 2.0, EGL/GBM in the harness and Cortex-A53 AOT packages. No Vulkan, Metal or new shader translation dependency is required on the Pi. VC4 GPU-job counts and Linux PSS remain platform-specific measurements. The installed setup remains unchanged.

**macOS Apple Silicon:** experimental native ARM64, with a Vulkan renderer over MoltenVK/Metal and a matching headless graphics host. Snake 3D FX bytecode, shader translation, image handoff, upright presentation and clean exit are demonstrated. Packaging/install scripts expose `.wasm` only until Darwin AOT is verified. Intel, Rosetta and universal Rustro binaries are out of scope. Broader game/frontend parity, redistribution signing and minimum OS/library versions remain unverified.

## Initial proof

Recorded on 2026-12-01: Apple M4 Max, macOS 27.2.1, native RetroArch 1.22.2 (`69a4f0ea`) and its bundled MoltenVK 1.3.0. The Mac core links WAMR and shader translators statically; `otool -L` shows only system libc++ and libSystem dependencies. No macOS security controls were disabled.

- Unchanged Snake 3D FX sources package as Mac `.wasm`. Standalone RetroArch displays the game upright through Vulkan/Metal, including High bloom/reflection; Low and Medium captures were also inspected in the harness.
- Three headless loads of 600 frames, High, scripted Right input: 1,133-1,174 uncapped fps, 106 ms first ready and 34 ms reloads with warmed shader/driver caches. First-frame work was 21-36 ms. These are offscreen core-plus-submit timings, not windowed RetroArch performance or cold-start guarantees.
- Each load delivered 480,000 stereo audio frames, including 5,743 non-silent frames. Peak RSS reached 88,448 KB; macOS physical footprint was 537,632 KB on the last load. Physical footprint includes different allocations from RSS and is not Linux PSS.
- The existing bytecode integration checks pass: same-frame input colors, geometry, offscreen textures, audio, persistent save RAM, invalid-memory/API traps and repeated loads. The software harness fixture also passes.
- Shared changes build and pass existing bytecode and native integration checks in the separate Pi validation checkout. The Pi's installed core and games were not replaced.

Remaining gates: native Darwin AOT, physical controllers, full pause/reset/save-state journeys, other games including Slipstream 3D, distribution signing and oldest supported OS versions. A captured idle game in the frontend and scripted input/audio in the harness do not establish those journeys.

### Ultra and native 4K follow-up

On the same machine and frontend, Snake 3D FX now has an explicit desktop Ultra scene in the shared cartridge. Standalone RetroArch reports `FX ULTRA at 3840x2160`, and its inspected 3840x2160 screenshot shows the detailed scene with the matching HUD label. This verifies native rendering rather than a 4K swapchain upscaling the old 360p preset. The existing Game Default/360p defaults and lower-preset scene paths remain unchanged.

The new scene exposed two compatibility defects:

- Legacy GLSL links varyings by name, but independently assigned SPIR-V locations disagreed when a fragment shader used only some vertex outputs. Filter inactive interfaces and match active fragment inputs to vertex-output locations by name. The existing offscreen-texture fixture now exercises an unused preceding varying; it failed before the translator fix and passes after it.
- RetroArch's startup metadata probes call `retro_set_environment` on the loaded core. Refreshing cached options there discarded the selected resolution and quality. Keep option registration there, obtain logging during `retro_init`, and read live settings during content load and explicit option updates. An existing lifecycle test reproduces the reset without this fix.

Three headless loads of 600 frames each, Ultra at 3840x2160 with scripted turns, eating, palette changes and inspected captures:

| Load | Uncapped FPS | Ready | First frame | Worst later frame |
| --- | --- | --- | --- | --- |
| First | 295.4 | 139.3 ms | 51.5 ms | 8.5 ms |
| Second | 237.7 | 52.2 ms | 38.4 ms | 15.9 ms |
| Third | 187.0 | 54.2 ms | 40.9 ms | 30.4 ms |

Each load delivered 480,000 stereo frames, including 5,743 non-silent frames. Peak RSS reached 148,720 KB; the last load's macOS physical footprint was 771,696 KB. These are warmed-cache offscreen core-plus-submit measurements with requested captures, not windowed RetroArch FPS or cold-start guarantees. Earlier runs with different camera coverage and cache/scheduling conditions were slower, around 73-80 FPS; these runs do not isolate the cause. The captured game grew from three to four segments, not a maximum-length geometry stress test.

The final normal-package smoke check also loaded Ultra/4K twice for 60 frames: 114.5-119.0 uncapped FPS, ready in 359.9 ms then 58.3 ms. Different run lengths and scene activity are not a controlled performance comparison.

After the lifecycle fix, the complete Mac bytecode integration checks pass. Shared runtime/SDK tests and Pi bytecode/native integration checks also pass in the isolated Pi checkout; its installed core and games were not replaced. Ultra graphics and performance were not validated on the Pi. The broader Mac parity gates above remain open.

## Evidence

- [RetroArch macOS installation and included video drivers](https://docs.libretro.com/guides/install-macos/).
- [Libretro hardware-context types](https://github.com/libretro/libretro-common/blob/master/include/libretro.h) and [Vulkan device, image and synchronization contract](https://github.com/libretro/libretro-common/blob/master/include/libretro_vulkan.h).
- [MoltenVK](https://github.com/KhronosGroup/MoltenVK): Vulkan portability implementation over Metal.
- [ANGLE's supported backends](https://chromium.googlesource.com/angle/angle/+/main/README.md): GLES translation to Metal is available, but frontend integration is a separate concern.
- [Pinned WAMR 2.4.6 Darwin build](https://github.com/wasm-micro-runtime/wasm-micro-runtime/blob/WAMR-2.4.6/product-mini/platforms/darwin/CMakeLists.txt), which selects AARCH64 for an ARM64 host.
- [Pinned WAMR compiler options](https://github.com/wasm-micro-runtime/wasm-micro-runtime/blob/WAMR-2.4.6/wamr-compiler/main.c): target triples and ABI options need explicit verification.
- Local boundaries at `c68bf8e`: `runtime/src/platform/linux.rs`, `harness/platform.h`, `harness/platform/linux.c` and `scripts/helpers/target.sh`. Output separation at `156d9ab`.
- Current drawing contract at `5ae318a`: `sdk/src/gpu.rs` (`Program::new`), `runtime/src/host.rs`, `runtime/src/gpu.rs` and `raylib/c/gl.c`. [0014](0014-raylib-in-wasm-for-rustro-games.md) records why raylib stays inside the WASM game.
