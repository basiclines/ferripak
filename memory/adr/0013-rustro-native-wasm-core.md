# Run WebAssembly games natively with Rustro

**Status:** Accepted. M0 to M3 are done on the Pi. Progress and evidence are in [Progress](#progress). Games now draw with raylib on an extended GPU API, see [0014](0014-raylib-in-wasm-for-rustro-games.md).

**Layout update:** [0015](0015-flat-workspace-and-platform-targets.md) removes Chromium and moves `rustro/core` to `runtime/`, with `sdk/`, `raylib/` and `scripts/` at the root. Paths and milestone notes below preserve the original implementation history.

## Context

Cartidgex plays web games in RetroArch by running Chromium (CEF) offscreen in a helper process ([0002](0002-chromium-helper-process.md)). On the target, a Raspberry Pi 3, every game we tried is laggy. This record explains why, and proposes a native successor called **Rustro**: a Rust libretro core that runs `.wasm` games compiled ahead of time to ARM code and draws them on the GPU.

This record is the handoff for building Rustro. It is meant to be read on its own.

### Target hardware

Checked on the device:

- **Board:** Raspberry Pi 3 Model B Rev 1.2, 4 Cortex-A53 cores, 905 MB RAM.
- **OS:** Debian 13.7, RetroArch 1.20.0 (`b2ceb50`), started from the homescreen on KMS (`video_driver = gl`, `video_context_driver = kms`).
- **GPU:** VideoCore IV through the Mesa `vc4` driver (`dtoverlay=vc4-kms-v3d`, `/dev/dri/card0` and `renderD128` present). It supports **OpenGL ES 2.0** and desktop OpenGL 2.1 only. No GLES 3, no WebGL 2.
- **RetroArch features:** `retroarch --features` reports OpenGL, OpenGLES, Vulkan, EGL, KMS, ALSA and PulseAudio video/audio support.

### Why the Chromium path is slow

- **No GPU in the browser.** VC4 can't do WebGL 2, and Chromium blocklists Mesa's software WebGL 2, so CEF renders WebGL with SwiftShader on the CPU and composites in software ([0008](0008-software-rendering-headless.md)). The GPU sits idle while the 4 CPU cores do the browser, JavaScript, 3D rasterizing and compositing.
- **Frame pacing tricks hit a ceiling.** The helper requests 2 browser frames per RetroArch tick and RetroArch receives 640x360 at 30 fps ([0011](0011-browser-frames-per-tick.md)). The 30 fps target is still not reached.
- **Startup and memory are heavy.** Every launch boots a full browser.

Cube demos on the Pi ([cartidgex/README.md](../chromium-poc.md#results-on-a-raspberry-pi-3)):

| Measurement | Cube Circuit (Three.js) | WASM Cube (software renderer) |
| --- | --- | --- |
| Distinct frames per second | 21.8-24.3 | 24.6-24.7 |
| Ready after load | 7.7 s | 7.4 s |
| Memory (PSS) | 585 MiB | 609 MiB |
| Right press to cube moved >40 px | 0.83-0.90 s | 1.03-1.24 s |

After [0011](0011-browser-frames-per-tick.md), software-path input latency medians were 92.5 ms (Cube Circuit) and 48.3 ms (WASM Cube). Compiling the game logic to WebAssembly didn't help, because the browser around it is the cost.

### Swapping web engines didn't help either

The same Snake 3D game in four engines, on the Pi ([cartidgex/README.md](../chromium-poc.md#snake-3d-engine-comparison)):

| Variant | fps while moving | Ready | `.cgx` size | Browser memory |
| --- | --- | --- | --- | --- |
| Three.js | 10-11.7 | 7.5-8.5 s | 137 KB | 403-424 MiB |
| Babylon.js | 8.4 | 9.7 s | 469 KB | 454 MiB |
| Bevy ECS rules + Three.js | 11 | 7.5 s | 282 KB | 428 MiB |
| Full Bevy (WebGL) | 2.6 | 51-55 s | 6.95 MB (25 MB WASM) | 528-612 MiB |

- All four keep about 360% CPU busy, so the Pi's 4 cores are saturated in every case.
- Babylon also needed a workaround: its `data:` BRDF texture is blocked by the cartridge's security policy ([0004](0004-private-game-origin.md)).
- Full Bevy takes over 4 minutes of cargo plus 2 minutes of `wasm-opt` to build.

### WASM-4 showed what native looks like, and where it stops

[WASM-4](https://github.com/aduros/wasm4) is a fantasy console. RetroArch's `wasm4_libretro` core runs `.wasm` carts with the wasm3 interpreter and a CPU framebuffer, with no browser. We ported our games to it (`games/snake-wasm4`, `games/snake-bevy-wasm4`, `games/wasm-cube-wasm4`; commits `5c62c21` and `0bbb013`) and measured on the Pi with frame limits off:

| Cart | Size | Frames per second |
| --- | --- | --- |
| Flat Snake (Rust) | 6.5 KB | about 1,870-2,600 |
| Cube (AssemblyScript, software 3D) | 3.5 KB | about 945 |
| Snake 3D (Bevy ECS rules, software 3D) | 275 KB | about 110 |

On the TV, every cart felt clearly smoother than any Chromium game. That's 5-100x faster than the browser path, **while still interpreted and drawn on the CPU**. The runtime overhead, not the Pi, was the bottleneck.

WASM-4 can't be the destination, because its limits are design choices that copy the Game Boy:

- 160x160 pixels with 4 colors (2 bits per pixel), so 3D needs dithering.
- A fixed 64 KB of memory. Bevy ECS only fit with nightly Rust, `build-std` and immediate-abort panics.
- No GPU. Our software 3D shows seam gaps and dithering artifacts.
- wasm3 is an interpreter, roughly 5-10x slower than native code (**Assumption**, from wasm3's published benchmarks, not measured here).

For comparison, PlayStation emulators run well on the same Pi because they execute compact native code and draw with simple fixed-function rendering. Rustro aims for the same shape: native code plus GPU drawing, with no browser in between.

## Decision

Build **Rustro**, a new libretro core written in Rust, in the `rustro/` folder. It runs games shipped as WebAssembly, compiled ahead of time to native ARM code by WAMR, and draws them on the GPU through RetroArch's hardware rendering interface. Games keep WebAssembly's sandbox and portability, but get full color, any resolution and real 3D.

### How a game runs

```mermaid
flowchart LR
  RA[RetroArch] -->|retro_run, input, audio, GL context| Core[rustro_libretro.so<br>Rust cdylib]
  Core -->|WAMR runtime| Game[game.aot<br>native aarch64 code]
  Game -->|host API imports| Core
  Core -->|GLES 2.0| GPU[VideoCore IV]
```

1. The player picks a game in RetroArch. RetroArch loads `rustro_libretro.so` and passes the game file.
2. The core starts WAMR and loads the game. An `.aot` file runs as native code. A plain `.wasm` falls back to WAMR's fast interpreter so games still work before they're compiled.
3. Each `retro_run`, the core reads the RetroPad, calls the game's `update` export, and the game issues draw calls through the host API. The core turns them into OpenGL ES 2.0 calls on RetroArch's framebuffer and submits the frame.
4. The game pushes audio samples. The core hands them to RetroArch's audio callback.

### Components

- **Core (`rustro/core`).** A Rust `cdylib` named `rustro_libretro` that exports the libretro C ABI (`retro_init`, `retro_load_game`, `retro_run` and the rest) with `extern "C"`. Libretro bindings are a small hand-written subset of `vendor/libretro/libretro.h`, which avoids needing `bindgen` and libclang on the Pi.
- **WebAssembly runtime: WAMR.** [WAMR](https://github.com/bytecodealliance/wasm-micro-runtime) 2.4.6, called through a thin hand-written FFI (`core/src/wamr.rs`). `wamrc` compiles `.wasm` to an `.aot` file for `--target=aarch64 --cpu=cortex-a53`, which loads and runs as native code. The on-device runtime is small C (no LLVM), built with CMake by `scripts/core/build.sh`.
- **GPU rendering.** The core asks RetroArch for a hardware context with `RETRO_ENVIRONMENT_SET_HW_RENDER` (`RETRO_HW_CONTEXT_OPENGLES2`) and loads GL functions through the callback's `get_proc_address`. `core/src/gl.rs` loads the 40 functions it uses with a small macro, so there's no [`glow`](https://crates.io/crates/glow) dependency ([M2](#m2-graphics-api-and-sdk-done)). It renders into `get_current_framebuffer()` and submits with `video_cb(RETRO_HW_FRAME_BUFFER_VALID, w, h, 0)`. Everything targets GLES 2.0 and GLSL ES 1.00, because that's VC4's ceiling.
- **Host API.** The functions games import from the `rustro` module:
  - **Graphics:** a WebGL 1-like subset with integer handles: buffers, shaders, programs, uniforms, textures, `draw_arrays`/`draw_elements`, clear and viewport. The core validates every handle and range against the game's memory.
  - **Screen:** the game declares its resolution (default 640x360, the current Cartidgex output). Full 32-bit color. Going above 640x360 means raising the core's max size, which makes every clear cost more ([M3](#m3-snake-3d-done)).
  - **Input:** RetroPad state per port as a button bitmask, plus analog sticks.
  - **Audio:** push interleaved 16-bit stereo PCM at a fixed rate. The SDK adds a small tone and noise synth on top.
  - **Saves:** a fixed-size save buffer exposed as `RETRO_MEMORY_SAVE_RAM`, so RetroArch persists it.
  - **Debug:** `trace(ptr, len)` to RetroArch's log.
- **Game contract.** A game exports `memory`, `start()` and `update()`. Metadata (title, resolution) lives in a `rustro` custom section, so a game stays one file.
- **SDK (`rustro/sdk`).** A Rust crate for `wasm32-unknown-unknown` that wraps the host API with safe types, plus a small math and mesh helper. Other languages (AssemblyScript, C, Zig) can call the same imports.
- **Game files.** RetroArch accepts `.aot` and `.wasm` (`supported_extensions = "aot|wasm"` in `rustro_libretro.info`). Package a game on the Mac with `scripts/games/package.sh`, which builds the `.wasm` and runs `wamrc` in Docker for the `.aot`, then install both on the Pi with `scripts/games/install.sh`. Games install into their own folder and playlist, like Cartidgex's games ([0010](0010-separate-engine-and-games.md)).

### Repository layout

This decision also splits the repository, so the new work doesn't mix with the old:

| Path | Contains |
| --- | --- |
| `ADR.md`, `FEATURES.md`, `AGENTS.md` | Shared guides for both cores |
| `memory/` | ADRs and feature docs for both cores |
| `games/` | All game sources, shared by both cores |
| `cartidgex/` | The legacy Chromium core, scripts, build output and its README |
| `rustro/` | The new core, SDK, scripts and its README |

Inside `rustro/`: a Cargo workspace with `core/` and `sdk/`, plus `rustro_libretro.info`, `scripts/core/` (`build.sh`, `install.sh`, `check.sh`), `scripts/games/` (`package.sh`, `install.sh`) and `README.md`. The first game goes in `games/snake-rustro/`.

### Milestones

Each milestone ends with a measurement on the Pi.

1. **M0, GPU spike:** a Rust core that only clears the screen to a color that changes with the D-pad, through the GLES 2.0 hardware context, launched from the RetroArch homescreen. This proves the riskiest assumption first.
2. **M1, runtime:** load a `.wasm` (interpreter) and its `.aot` (native), call `start` and `update`, read input and log. Compare interpreter and AOT speed on a compute loop.
3. **M2, graphics API and SDK:** port WASM Cube as a GPU-drawn spinning cube. Measure fps, load time and memory at 640x360.
4. **M3, Snake 3D:** port Snake 3D using the shared `games/shared/snake-ecs` rules (`bevy_ecs`) with audio and saves. Compare against the tables above.
5. **Later, optional:** a WASM-4 compatibility mode that maps WASM-4's memory registers (palette at `0x04`, gamepad at `0x16`, framebuffer at `0xa0`) onto a texture, so existing WASM-4 carts run unchanged.

Goals for M3 on the Pi (targets, not measurements): a steady 60 fps at 640x360, ready in under 1 s, under 100 MB of memory, and input reflected on the next frame.

**Estimate:** about 1,200-1,500 lines for the core, 300 for the SDK and 300 for the Snake port, across roughly 15-20 files.

## Rejected alternatives

- **Keep optimizing Cartidgex.** Frame scheduling ([0011](0011-browser-frames-per-tick.md)) and audio fixes ([0012](0012-keep-audio-capture-on.md)) helped, but games stay at 8-25 fps, take 7-10 s to start and use 400-600 MiB. Without GPU WebGL on VC4, the browser can't use the Pi's GPU.
- **A different web engine.** Three.js, Babylon.js, Bevy ECS with Three.js and full Bevy were all CPU-bound at about 360% CPU. Full Bevy was the slowest.
- **Use RetroArch's WASM-4 core as is.** It's fast, but limited to 160x160, 4 colors, 64 KB of memory and CPU drawing.
- **Fork the WASM-4 core.** It's C around the wasm3 interpreter, and its API is built around a 2-bit framebuffer. Adding color, resolution and a GPU would replace most of it, and it would stay interpreted.
- **An interpreter-only runtime (wasm3).** Simpler, but slower than native code. WAMR keeps an interpreter as a fallback and adds ahead-of-time compilation.
- **Write the core in C.** Libretro is a C ABI, so C is the default. Rust was chosen so the core, SDK and games share one language, and for memory safety at the boundary where game code passes pointers into the host.
- **Software rendering on the CPU at higher resolution.** 640x360 is 9x the pixels of 160x160. Snake 3D's software renderer already drops to about 110 fps at 160x160, so it would fall well below 60 fps, while the GPU sits idle.

## Consequences

- **Smoother games.** Game logic runs as native ARM code and drawing moves to the GPU, which the browser path never used.
- **Fast start and small footprint.** No browser to boot. Games are one file.
- **Same games, new reach.** Rust games can share rules with the web versions, as `snake-ecs` already does.
- **Cartidgex stays.** It remains the way to play existing web games. Rustro games are a new format, not `.cgx` cartridges.
- **New API to maintain.** Games target Rustro's host API, not the web platform or WASM-4. Version it from the start, for example by checking an exported `rustro_api_version`.
- **GLES 2.0 is the ceiling.** No instancing, no multiple render targets, limited texture formats and small shaders. This must hold while the Pi 3 is a target.
- **AOT files are tied to the runtime.** An `.aot` built by one WAMR version may not load in another. Pin the WAMR version, rebuild `.aot` files when bumping it, and keep the `.wasm` fallback.
- **More toolchain.** Building needs Rust, CMake and a C compiler for WAMR, and Docker on the build machine for the LLVM-based `wamrc`.
- **Security boundary moves.** Cartidgex relied on Chromium's sandbox ([0005](0005-keep-chromium-sandbox.md)). Rustro relies on WebAssembly's memory isolation plus strict validation of every host call. Games get no file system or network access.

## Parity

- **Raspberry Pi 3 (ARM64):** GLES 2.0 on VC4. `.aot` files are compiled for `aarch64` and `cortex-a53`.
- **x86-64 desktop:** RetroArch may offer a newer GL context, but the core still requests GLES 2.0-compatible rendering so games look and behave the same. `.aot` files are per-architecture, so the desktop needs its own `x86_64` build or falls back to the interpreter.

## Progress

### M0, GPU spike: done

The core clears the screen to a color picked by the D-pad: grey at rest, red for Up, green for Down, blue for Left and yellow for Right.

- **Real homescreen run.** From pi-home, the RetroArch card opened RetroArch on KMS. Load Core listed "Rustro (WebAssembly games)", and Start Core showed the grey frame in RetroArch's 16:9 box. Holding Up turned it red and Right turned it yellow, and releasing returned grey. Colors were read back from the HDMI scanout buffer. Quitting returned to pi-home with RetroArch's config unchanged.
- **The grant needs no fallback.** RetroArch 1.20.0 on the Pi is built against GLES, so a desktop GL request would be refused. The GLES 2.0 request works as designed.
- **Headless check.** `rustro/scripts/core/check.sh` drives the core through a small C frontend on Mesa's VC4 driver (`OpenGL ES 2.0 Mesa 26.2.7 on VC4 V3D 2.1`) and asserts the colors. It was ready in 55 ms, ran 142 fps uncapped and peaked at 64 MB (60 MB PSS). Input shows on the same frame it's held. Breaking the Up mapping makes the check fail.
- **Rust toolchain pin.** Rust 1.97.1's `rustc` segfaults on the Pi 3 whenever cargo passes `--check-cfg`, so no cargo build works. `rustro/rust-toolchain.toml` pins 1.96.0, which builds the core in about 4 s.
- **Test setup notes.** The HDMI connector reads disconnected when the TV is off, and RetroArch's KMS context then fails. The run forced the connector on (`/sys/class/drm/card0-HDMI-A-1/status`), which gave 1024x768, and restored detection afterwards. VC4 scans out T-tiled buffers, so screen grabs need detiling.

### M1, runtime: done

The core loads a game file, starts WAMR, checks the game's `rustro_api_version`, then calls `start` once and `update` every frame. Games import `trace`, `input`, `clear_color` and `clear` from the `rustro` module. A test cart (`rustro/scripts/core/helpers/test-cart`) logs a hello, computes a small Mandelbrot each frame as load, and clears to the M0 D-pad colors.

- **Native code is about 4.7x faster.** Headless on the Pi, 600 frames each, including the GL clear and frame submit: bytecode ran 85 fps (worst frame 17 ms), native ran 400 fps (worst 3.4 ms).
- **Fast start, flat memory.** First load was ready in 42 ms as bytecode and 31 ms as native code. Reloads took 13 ms and 4 ms. Memory peaked at 70 MB either way and stayed flat across three load and unload cycles.
- **A crash stops the game, not RetroArch.** A read outside the game's memory stops it with "The game stopped: Exception: out of bounds memory access" in the log and RetroArch's on-screen message, and the last frame stays up. Native code catches this with WAMR's guard pages (an 8 GB address reservation), so checks cost nothing per access. One quirk: `wamrc` deletes a load whose value is never used, so that read doesn't trap in native code while the interpreter traps. It reads nothing, so isolation holds.
- **A thin FFI instead of `wamr-rust-sdk`.** The SDK isn't on crates.io, its `wamr-sys` needs bindgen and libclang (missing on the Pi), and it pins a WAMR commit older than 2.4.6. The core needs about 15 C functions, so `core/src/wamr.rs` declares them by hand. `build.sh` downloads WAMR 2.4.6, checks its sha256 and builds only the runtime, once: 77 s on the Pi with `JOBS=2`.
- **SIMD off.** WAMR's default SIMD build downloads a library with git, which the Pi doesn't have. The runtime builds with SIMD off, and `aot.sh` passes `--disable-simd` to match.
- **`wamrc` runs in Docker.** WAMR only ships x86-64 `wamrc` binaries. `aot.sh` builds `wamrc` 2.4.6 against LLVM 18 in a Debian image once, then compiles for `aarch64`/`cortex-a53`. The 1.3 KB test cart becomes a 2.7 KB `.aot` that loads on the Pi.
- **Checks.** `check.sh` plays both files twice and asserts the colors, the load kind, one hello per load and the trap. Breaking input, native detection, start-once or trap handling each makes it fail.
- **Not yet in real RetroArch.** M1 ran in the headless frontend only. The real-frontend run moved to M2, which needs a game playlist anyway.

### M2, graphics API and SDK: done

WASM Cube is ported to the GPU (`games/wasm-cube-rustro`) and plays from RetroArch's Rustro playlist. Like the Cartidgex version, the D-pad moves the cube and A makes it pulse.

- **Real RetroArch run.** `scripts/games/install.sh` copied the game and wrote `Rustro.lpl`. From pi-home: RetroArch, Playlists, Rustro, WASM Cube, Run. The cube rendered in RetroArch's 16:9 box on HDMI, holding Right then Up moved it to the top right, and quitting returned to pi-home with RetroArch's config unchanged. Frames were read back from the HDMI scanout buffer.
- **Two orders of magnitude past the browser.** Headless on the Pi, 600 frames per load, 3 loads each. Cartidgex delivers distinct frames under a 30 fps cap, while Rustro runs uncapped, so the fps rows show headroom rather than a like-for-like race.

  | Measurement | Cartidgex WASM Cube | Rustro `.wasm` | Rustro `.aot` |
  | --- | --- | --- | --- |
  | Frames per second | 24.6-24.7 | 324-333 | 328-337 |
  | Ready after load | 7.4 s | 91 ms, then 30-48 ms | 77 ms, then 24-36 ms |
  | First frame, which compiles the shaders | Not measured | 22-50 ms | 21-48 ms |
  | Worst later frame | Not measured | 3.3-4.1 ms | 3.2-7.7 ms |
  | Memory | 609 MiB PSS | 70 MB PSS, 81 MB peak | 70 MB PSS, 81 MB peak |
  | Game file | Not measured | 36 KB | 64 KB |

  Native code barely matters here because the cube's logic is tiny. The frame is GPU work and RetroArch's frame submit.
- **Graphics API.** 18 new imports, a WebGL 1-like subset: buffers, shaders, programs, attribute and uniform locations, `uniform1f`, `uniform3f`, `uniform4f`, `uniform_matrix4fv`, depth test and face culling, `draw_arrays` and `draw_elements`. The cube makes about 13 host calls per frame.
- **Handles, not GL names.** Games get small integer handles. `core/src/gpu.rs` maps them to GL objects and checks each handle's kind, and every pointer arrives with its length so WAMR bounds-checks it. A misuse stops the game with a reason, such as "handle 3 is a buffer, not a program" or "vertex shader failed:" plus the first log line, with the full log in RetroArch's log. Errors raised inside host functions stop the game in the interpreter and in native code alike.
- **Clean GL state around each frame.** The core resets the program, buffers, attribute arrays and capabilities before and after the game draws, so the game and RetroArch's menu can't leak state into each other. It costs nothing measurable: the M1 test cart still runs 84.7 and 398 fps.
- **Depth costs 1.4 ms per frame.** The core asks RetroArch for a depth buffer, and clearing it makes VC4 write depth back to memory every frame. With the depth clear, the test cart drops from 85 to 76 fps as bytecode and from 400 to 256 fps native. Clearing color only brings both back. 3D needs depth, so the clear stays. `glDiscardFramebufferEXT` is the fix to try if Snake needs the time.
- **A hand-written GL loader instead of `glow`.** The core needs 38 GLES 2.0 functions. A `gl_api!` macro in `core/src/gl.rs` declares and loads them through RetroArch's `get_proc_address`, which keeps one less dependency and context type.
- **SDK.** `rustro/sdk` is the crate `rustro-sdk`, imported as `rustro`. The `game!` macro exports the game contract and sends panics to the log. It adds `buttons`, a `gpu` module (`Buffer`, `Program`, `Uniform`, `attribute`, `clear`, `draw`), `math::Mat4` and `mesh::cube()`. Host tests check matrix order, rotations, the orthographic projection and the cube's face winding. Games in `games/` use it as a path dependency from their own workspace.
- **Packaging.** `scripts/games/package.sh GAME_DIR` on the Mac builds the `.wasm`, names it from `[package.metadata.rustro] title` and compiles the `.aot`. `scripts/games/install.sh` on the Pi copies them into `~/Games/rustro` and rebuilds the playlist, which lists each game once and prefers the `.aot`.
- **Checks.** `check.sh` now also holds B, which draws a magenta square through the whole pipeline, and triggers 5 misuses that must stop the game. Removing each validation makes the check fail. Removing the element-buffer check crashes the core, because GL then reads the index offset as a host pointer.
- **Not built yet.** Screen size and metadata in a custom section, textures, viewport, blending and deleting objects. Audio and saves come with Snake in M3. If RetroArch ever recreates the GL context, old handles point at nothing and the game stops with "handle N doesn't exist". `API_VERSION` stays 1, since no game shipped on M1's API.

### M3, Snake 3D: done

Snake 3D is ported (`games/snake-rustro`) and plays from RetroArch's Rustro playlist. It runs the same `bevy_ecs` rules as the web versions (`games/shared/snake-ecs`), with their camera, palettes, HUD and sounds. The D-pad steers, each pill changes the scene's colors and A restarts. The best score survives restarts and reloads.

- **Real RetroArch run.** From pi-home: RetroArch, Playlists, Rustro, Snake 3D, Run. The snake steered, ate, changed palette and chirped, and quitting returned to pi-home. Over 10 s of play RetroArch flipped a steady 60.0 fps (601 flips, worst gap 16.7 ms), with 2 GPU jobs per frame: 3.5 ms for the game and 2.1 ms for RetroArch's present. Every recorded eat sound arrived as one unbroken 120 ms tone.
- **Goals met.**

  | Goal | Target | Measured |
  | --- | --- | --- |
  | Frame rate at 640x360 | Steady 60 fps | 60.0 fps in RetroArch, 136-156 fps uncapped headless |
  | Ready after load | Under 1 s | 115 ms native, 221 ms bytecode, faster on reloads |
  | Memory | Under 100 MB | 75 MB PSS, 86 MB peak, flat after the third load |
  | Input | Next frame | The core passes input on the frame it's held. Snake turns on its next grid step, like the web versions |

- **The first RetroArch run hit 36 fps, from two GPU traps.** Headless ran 140+ fps, yet RetroArch flipped 35.6 fps and audio broke into gaps of about 100 ms. Kernel traces and gdb inside Mesa's VC4 driver found two causes, about 28 ms of GPU work per frame together:
  - **A 2048x2048 framebuffer.** RetroArch sizes a core's framebuffer as a power-of-two square covering its max size. The core reported 1280x720, so every clear filled 2048x2048, about 13 ms on VC4. The core now reports 640x360, which gives 1024x1024.
  - **One GPU job per draw.** RetroArch's present samples the core's framebuffer texture and leaves it bound. Mesa only refreshes texture bindings for programs that sample, and game shaders don't, so VC4 sees every game draw as reading the framebuffer it writes and flushes a job first. Unbinding alone changes nothing. Before each frame, `Gpu::release_texture` unbinds it and validates with a tiny sampling program and a one-vertex draw, which does no GPU work.
- **The headless check now behaves like RetroArch.** `headless.c` presents each frame by sampling the core's texture and counts VC4 GPU jobs. `check.sh` fails if 10 frames with a draw take more than 20 jobs. The old core took 29, and removing the fix or only its draw brings 29 back. Headless Snake went from 30.5 fps, matching RetroArch, to 136-156 fps.
- **Audio.** Games push 16-bit stereo at 48 kHz through `audio`. The SDK's `audio::play` synthesizes sine or noise with a pitch glide and fade, like the web versions' Web Audio blips, and sends 800 frames per update. RetroArch's audio starves whenever a game drops below 60 fps, which is what broke the sound before the GPU fixes. A length that isn't whole stereo frames stops the game.
- **Saves.** The core exposes 4 KB of save RAM, which RetroArch writes to `saves/Rustro/<game>.srm`. Games use `save_read` and `save_write`, and Snake keeps its best score in the first 4 bytes. Writing more than 4 KB stops the game.
- **SDK.** Adds `audio`, `save`, `Mat4::perspective`, `Mat4::look_at`, `mesh::sphere`, `Buffer::update`, `gpu::draw_vertices` and `gpu::disable_attribute`.
- **Checks.** `check.sh` also asserts the test cart's tone, a save that counts loads, and the audio trap. Breaking zeroing, save writes, the trap, the audio callback or the SDK flush each fails it. The SDK's 10 host tests cover the synth, projection, camera and sphere, and 12 mutations were all caught.
- **Size.** Snake is 565 KB as `.wasm` and 936 KB as `.aot`, mostly `bevy_ecs`. The core is 1,286 lines and 778 KB, the SDK 708 lines with tests, and Snake 354 lines plus the 232 shared rule lines.
- **`API_VERSION` stays 1.** The three new imports (25 in total) only add to the API, and no game shipped on the old one.
- **Not built yet.** Draw-range checks, screen sizes above 640x360, deleting objects and a per-frame audio cap. Textures, framebuffers, viewport, blending and uniform arrays came later for raylib, 47 imports in total ([0014](0014-raylib-in-wasm-for-rustro-games.md)). Lighting approximates Three.js without specular. WAMR's trap handler is only verified headless, not inside RetroArch. The depth clear still costs about 1.4 ms, which Snake doesn't need back.

## Assumptions and open questions

Verify these in the milestone that needs them:

- **Verified (M0):** RetroArch's `gl` driver on Pi KMS grants a GLES 2.0 hardware context to cores. See [Progress](#progress).
- **Changed (M1):** `wamr-rust-sdk` was dropped for a thin hand-written FFI. See [M1](#m1-runtime-done).
- **Verified (M1):** `wamrc` cross-compiles for `aarch64`/`cortex-a53` from the Mac, in Docker, and the result loads on the Pi.
- **Settled (M1):** the core builds on the Pi like Cartidgex (`JOBS=2`). WAMR's runtime takes 77 s once.
- **Verified (M2):** host functions can stop a game with a trap, through `wasm_runtime_set_exception`, in the interpreter and in native code.
- **Verified (M2):** games in the `games/` workspace build against `rustro/sdk` as a path dependency.
- **Assumption (M2):** draw calls aren't checked against buffer sizes. VC4's kernel validator should reject vertex and index reads past a buffer's end, and those reads touch GPU buffers rather than host memory. Not tested.
- **Settled (M3):** graphics API shape. Snake runs 136-156 fps uncapped with direct import calls. Its slowdown came from GPU job splitting, not call overhead, so there's no command buffer.
- **Verified (M3):** RetroArch sizes a core's framebuffer as a power-of-two square of its max size, and leaves the core's texture bound after its present. See [M3](#m3-snake-3d-done).
- **Open:** Wasmtime is a pure-Rust runtime with its own precompilation and wasn't evaluated. Revisit only if WAMR blocks M1.
