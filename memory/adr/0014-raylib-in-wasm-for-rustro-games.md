# Draw Rustro games with raylib compiled into the wasm

**Status:** Accepted

## Context

Snake 3D on Rustro ([0013](0013-rustro-native-wasm-core.md)) runs its rules on `bevy_ecs`, but draws with a hand-written renderer: its own shaders, lighting, cube and sphere meshes, and a bitmap HUD font, 294 lines in `games/snake-rustro`. Every new game would have to write materials, meshes, text and blending again. The goal was to keep Bevy ECS for game logic and borrow the rendering from an existing engine.

The Pi 3 sets the ceiling. Its VideoCore IV GPU speaks OpenGL ES 2.0 only, and Rustro gives games a WebGL 1-like host API on top of it. Games run inside WAMR's sandbox and can only reach the GPU through those host imports.

## Decision

Games draw with **raylib 6.2, compiled from C into the game's `.wasm`**, on top of Rustro's GPU imports. Bevy ECS keeps the rules. The game is still one sandboxed `.wasm` or `.aot`, and the core still checks every GPU call.

- **The `raylib/` crate** builds raylib's shapes, textures, text and models modules with clang for `wasm32-wasi` and links WASI's libc statically. `scripts/games/helpers/fetch-raylib.sh` pins raylib 6.2 and wasi-sysroot 22 by sha256. Rust games call raylib through a small FFI in `src/lib.rs`.
- **A GLES2 shim** (`c/gl.c`) points rlgl's GL function pointers at Rustro's imports. Buffers, textures, framebuffers and renderbuffers pass straight through, because the core's handles behave like GL names. Shader and program names are slots that collect sources and attributes, because the host compiles and links in one call. GL calls the host lacks stop the game with "raylib called GL the Rustro host doesn't support:" and the call.
- **A platform layer** (`c/platform.c`) replaces raylib's window code. RetroArch owns the window, the context and the frame loop, so it only reports the screen size, counts frames for `GetTime`, puts back the GL state the core resets each frame, and turns WASI's files and clock into no-ops.
- **22 new host imports**, 47 in total: `buffer_sub_data`, `vertex_attrib4f`, textures, framebuffers and renderbuffers, `uniformfv` and `uniformiv`, `viewport`, `depth_mask`, `depth_func`, `blend_func` and `blend_equation`. Each checks its handles and lengths like the rest. They only add to the API, so `API_VERSION` stays 1.
- **Input, audio and saves stay in the Rustro SDK.** Games never call raylib's input or audio. `games/shared/snake-play` is the Play loop both Snake renderers share: RetroPad steering, restart, sounds and the best-score save.

### How we got here

1. **Probe** (`games/raylib-probe`, 34 lines): a lit cube and `DrawText` from Rust. It ran 131.5 fps headless on the Pi, ready in 251 ms.
2. **Snake 3D raylib** (`games/snake-raylib`, 140 lines): the same game as Snake 3D, with the same rules, camera, palettes, cubes and sounds. Its 3D scene at frame 400 is pixel-identical to Snake 3D's; only the HUD font differs.
3. **Snake 3D FX** (`games/snake-fx`, 506 lines with shaders): the same rules with a heavier look to find the Pi 3's limits. A lit shader with hemisphere light, sun, specular, a point light on the pill, grid lines, emissive, fog and gamma. Post-processing with a bright pass, a separable blur, bloom and an S-curve grade with vignette. A mirrored floor reflection, 36 particles per pill and camera sway and shake. SELECT cycles three quality presets: Low draws straight to the screen, Medium adds the grade and quarter-size bloom, and High adds the reflection and half-size bloom.

### Measurements

Pi 3, "OpenGL ES 2.0 Mesa 26.2.7 on VC4 V3D 2.1", 640x360. Headless rows are uncapped, 600 frames, with a RetroArch-like present, from `harness/headless.sh`.

| Game | Headless fps | Ready | Worst frame | Peak memory | `.wasm` | `.aot` |
| --- | --- | --- | --- | --- | --- | --- |
| Snake 3D (hand-written) | 147.0, 153.8 | 270-286 ms | 6.8-10.9 ms | 80.3 MB | 567 KB | 936 KB |
| Snake 3D raylib | 138.2, 138.5 | 275-332 ms | 8.0-11.2 ms | 81.6 MB | 662 KB | 1,167 KB |
| Snake 3D FX, Low | 108.3 | about 370 ms | 13.7 ms | 82.6 MB | 677 KB | 1,212 KB |
| Snake 3D FX, Medium | 79.0 | about 352 ms | 18.8 ms | 82.6 MB | | |
| Snake 3D FX, High | 68.7 | about 360 ms | 16.7 ms | 82.6 MB | | |

Both Snakes report the same audio, so the rules match. In real RetroArch, launched from pi-home at 1024x768, every FX preset held 60.0 fps (High over 20 s, Low and Medium over 8 s each), with no frame over 20 ms and RetroArch peaking at 130.5 MB. High is the default.

## Rejected alternatives

- **Keep the hand-written renderer.** The fastest option (147-154 fps), and it stays as the reference. But each game re-implements meshes, lighting and text, which is the work we wanted to stop doing.
- **Full Bevy.** Bevy renders through wgpu, and wgpu's GL backend rejects anything below GLES 3.0 (`wgpu-hal` 30.0.2, `src/gles/adapter.rs`). Its wasm build also imports 453 wasm-bindgen functions meant for a browser. Not possible on the Pi 3.
- **Bevy ECS + Three.js.** Three.js dropped WebGL 1 in r163 ("WebGL 1 is not supported since r163"), and it needs a JavaScript engine. Embedding one brings back the CPU cost that made Cartidgex slow.
- **Bevy ECS + macroquad.** GLES 2 and pure Rust, and its wasm imports plain GL functions Rustro could serve. It has meshes, textures and a camera, but no lighting or materials, so we'd still write the shaders raylib gives us.
- **raylib in the host.** Faster calls, but the game would hand the core a drawing API with C pointers and raylib's whole surface to validate, which breaks the sandbox from [0013](0013-rustro-native-wasm-core.md). Compiled into the wasm, raylib is just game code.
- **Move to a Pi 4 or 5.** Their V3D GPUs speak GLES 3.1, which would let wgpu-class renderers run. Out of scope: the Pi 3 is the target.

## Consequences

- A raylib game is about half the code of the hand-written one (140 versus 294 lines) and gets meshes, materials, shaders, render textures, blending and text for free.
- It costs about 8% of headroom (138 versus 147-154 fps headless) and about 230 KB more `.aot`, which is raylib itself. Both are far from the 60 fps budget in RetroArch.
- Building games now needs a clang with the wasm32 target (Apple's `/usr/bin/clang` works, or set `CC`) and rustup's `llvm-tools` for `llvm-ar`, because Apple's `ar` can't index wasm objects. The first build downloads raylib and the WASI sysroot into `.build/` at the repository root.
- raylib is pinned at 6.2. A new version can call GL the shim doesn't map, which stops the game with the call's name rather than misdrawing.
- VC4 limits raylib must respect: at most 8 vertex attributes, so the build sets `SUPPORT_GPU_SKINNING=0`; and a uniform declared in both shaders must have the same precision, so FX passes eye direction through a varying.
- The shim stops the game on calls the host doesn't offer: `glGenerateMipmap`, `glTexSubImage2D`, `glScissor`, the separate blend functions, `glTexParameterf` and `glReadPixels`. raylib functions that need them, like mipmaps, scissor mode and screenshots, don't work yet.
- raylib's render textures come out upside down; draw them with a negative source height.
- `check.sh` covers the new imports: holding L2 draws through an off-screen texture and expects cyan, R2 sends a texture with the wrong byte count and L3 attaches a texture with no framebuffer bound, and both must stop the cart.
- Snake 3D stays as the reference renderer, sharing `snake-ecs` rules and `snake-play` with Snake 3D raylib and FX.
- **Not verified:** 1080p in real RetroArch. The Pi's console framebuffer is 848x480, so with a forced 1080p EDID RetroArch's KMS context finds no encoder and exits. Testing it needs a boot change to the console mode.

## Parity

Rustro runs only on the Raspberry Pi 3 today. Games build on the Mac, and the core and headless checks on the Pi. No x86-64 desktop build has been tried.
