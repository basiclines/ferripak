# Headless harness

A tiny libretro frontend that plays cores with no display or controller. It holds RetroPad buttons on chosen frames, reads pixels back and prints timing, memory and audio counts. Ferripak's `scripts/core/check.sh` uses it.

`headless.c` owns the shared runner. `graphics_gl.c` and `platform/linux.c` provide GLES presentation, EGL/GBM, Linux memory reporting and VC4 job counting. `platform/macos.cpp` provides a Vulkan device over MoltenVK, libretro command-buffer/image submission, capture and macOS memory reporting.

## Run it

```sh
harness/headless.sh CORE [CONTENT] [options]
```

The first run compiles the runner and native backend into `.build/<OS>-<machine>/`, and again whenever a source or platform header changes. Linux needs a C compiler plus `libegl-dev`, `libgles-dev` and `libgbm-dev`. Apple Silicon needs C/C++, Homebrew Vulkan headers and RetroArch's bundled MoltenVK framework; set `FERRIPAK_MOLTENVK` for another framework path.

| Option | What it does |
| --- | --- |
| `--frames N` | Plays N frames per load, 600 by default. Frames count from 0. |
| `--cycles N` | Loads, plays and unloads the game N times |
| `--paced` | Runs at the core's frame rate, like RetroArch with vsync, instead of as fast as possible |
| `--hold BUTTON@FROM-TO` | Holds a button from frame FROM to TO, inclusive. Buttons: `B Y SELECT START UP DOWN LEFT RIGHT A X L R L2 R2 L3 R3` |
| `--probe FRAME` | Prints the centre pixel after that frame |
| `--shot FRAME:FILE.ppm` | Saves that frame as a PPM image |
| `--save FILE` | Loads the save RAM from FILE after each load and writes it back before each unload, like RetroArch's `.srm` files |
| `--save-dir DIR` | The save and system folder the core sees, `/tmp` by default |
| `--opt KEY=VALUE` | Answers `RETRO_ENVIRONMENT_GET_VARIABLE` for a core option (repeatable) |

Examples, from the repository root:

```sh
# Ferripak: a native cart, Up held on frames 10-12, two loads
harness/headless.sh dist/linux-aarch64/ferripak_libretro.so ~/Games/rustro/"WASM Cube.aot" \
  --cycles 2 --hold UP@10-12 --probe 10

# Experimental Mac backend, using the same game and input contract
harness/headless.sh dist/macos-aarch64/ferripak_libretro.dylib \
  "games/dist/macos-aarch64/Snake 3D FX.wasm" --cycles 3 --hold RIGHT@5-7
```

## What it prints

After each load:

- `probe FRAME R G B`: one line per `--probe`
- `ready_ms`: time from load to the core's first frame, which may be a loading screen
- `frames N seconds S fps F first_ms MS worst_ms MS`: the first frame is timed on its own, since games set up there
- `memory hwm_kb ...`: peak RSS, followed by Linux `pss_kb` or macOS `footprint_kb`. These are different native measurements, not directly comparable.
- `audio_frames N loud N`: stereo frames received, and how many weren't silent
- `gpu_jobs N`: GPU jobs submitted, counted on a Raspberry Pi's VC4 only. Other GPUs print 0.

The core's own messages go to stderr as usual.

## How cores draw

- **Software cores**, like the test fixture, send XRGB8888 frames. That's the only pixel format the harness reads.
- **GPU cores**, like Ferripak, ask for an OpenGL ES 2.0 context and get one on the GPU's render node, with no display. After each frame the harness draws the picture to a screen-sized target and leaves its texture bound, as RetroArch does. That keeps GPU costs like RetroArch's. A `gl` line names the driver.
- **Vulkan cores on Mac** get the real libretro Vulkan interface over MoltenVK. The harness submits the core's command buffers and waits for completion. It reads pixels only for probes/shots, not normal frames. A `vulkan` line names the GPU; CPU Vulkan devices are refused. This offscreen submission excludes RetroArch's window/compositor costs, so its uncapped FPS is not the frontend's FPS.

## Check the harness

```sh
harness/check.sh
```

It plays `fixture.c`, a tiny software core, and checks input, probes, shots, repeated frames and pacing. Each check fails when its behavior in `headless.c` is broken.
