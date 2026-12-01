# Chromium POC archive

> Historical Cartidgex POC, retired by [0015](adr/0015-flat-workspace-and-platform-targets.md) and indexed under [historical evidence](../ADR.md#historical-evidence). The Chromium source, browser/WASM-4 games and old scripts were removed. Commands below preserve experimental context; they do not operate the current checkout. Pre-publication revision IDs may not resolve in this repository's fresh Git history. Current instructions are in [DEVELOPMENT](../DEVELOPMENT.md); current measurements are indexed in the [performance snapshot](features/performance.md).

A Linux libretro core that plays web games packaged as `.cgx` cartridges inside RetroArch. Install the core once, then add or remove games by dropping `.cgx` files into a folder. Chromium (CEF) renders each game offscreen in a helper process, so no browser window ever opens.

Two sample cartridges ship in `../games/`: **Cube Circuit** (Three.js, WebGL) and **WASM Cube** (a software renderer compiled to WebAssembly). Move the cube with the RetroPad D-pad and press A for a tone. **Snake 3D** ships in four engine variants for comparison; see [Snake 3D engine comparison](#snake-3d-engine-comparison).

## Product guides

- [FEATURES.md](../FEATURES.md): current native features and the retired browser inventory.
- [ADR.md](../ADR.md): browser decisions 0001-0012 and the native successor's architecture.

## Where things live

This section describes the removed Chromium-based core. Commands below used to run from `cartidgex/`, with comparison games beside it in `games/`; those browser and WASM-4 sources are no longer in the checkout. The native successor is Ferripak ([0013](adr/0013-rustro-native-wasm-core.md)).

- `src/core.cpp`: RetroArch lifecycle and video, input and audio callbacks.
- `src/host.cpp`, `src/channel.hpp`: CEF browser process and shared core/helper buffers.
- `../games/`: sample game sources and their ready-to-install `.cgx` cartridges. Code shared between games lives in `../games/shared/`.
- `scripts/core/`: build and install the core; `scripts/games/`: package and install games. Each has a `helpers/` folder.
- `CMakeLists.txt`: build the core and helper and assemble the CEF runtime bundle.

## The .cgx cartridge

A `.cgx` is a zip archive with a `manifest.json` at the root and any folder layout beside it.

```json
{
  "id": "dev.cartidgex.wasm-cube",
  "title": "WASM Cube",
  "version": "1.0.0",
  "author": "Cartidgex",
  "description": "A cube drawn by a WebAssembly software renderer.",
  "entry": "app/index.html"
}
```

| Field | Required | Meaning |
|---|---|---|
| `title` | yes | Shown in the core log and startup message. |
| `entry` | yes | Path of the HTML file to load, relative to the zip root. Letters, digits, `.`, `_`, `-` and `/` only, no leading `/`. The file must exist. |
| `id`, `version`, `author`, `description` | no | Plain text metadata. If present they must be non-empty strings. |

The page sees the cartridge as `https://game.invalid/`. Every request is answered from the zip by the helper (no web server, no files on disk), with explicit MIME types for `.js`, `.mjs` and `.wasm`, so ES modules, `fetch()` and WebAssembly work. Relative URLs resolve from the page, so a `.wasm` loaded from a script should use `new URL('../wasm/cube.wasm', import.meta.url)`. A strict Content-Security-Policy allows only same-origin assets plus WebAssembly, and any navigation or popup away from the origin is blocked. Games must bundle every asset; there are no CDN dependencies.

Games read the D-pad as arrow keys and A as Space. They create their `AudioContext` only after a button press, as the browser's autoplay rules require.

### Pack a game

```sh
scripts/games/package.py ../games/cube-circuit                 # whole folder, writes ../games/cube-circuit.cgx
scripts/games/package.py ../games/wasm-cube --route app        # only manifest.json and app/
scripts/games/package.py ../games/wasm-cube out.cgx --route app  # custom output path
```

`package.py` checks the manifest, makes sure the entry exists, and writes a deterministic zip (sorted entries, fixed timestamps, no dot-files). Use `--route` to keep source files in the game folder without shipping them: only `manifest.json` and that subfolder go into the cartridge, and the entry must be inside it. WASM Cube keeps its AssemblyScript source and `package.json` next to `app/` (`npm install && npm run build` writes `app/wasm/cube.wasm`).

### Errors you will see on screen

A broken cartridge never opens a blank window. The core shows the reason with RetroArch's on-screen message and the helper exits cleanly:

- `Not a valid .cgx file (a zip archive is expected).`
- `No manifest.json at the root of the .cgx.`
- `manifest.json is not a valid JSON object.`
- `The entry file "missing.html" is missing from the .cgx.`

## Build and run (Linux)

Four scripts cover the whole flow. Helper code (CEF download, RetroArch paths, playlist writer, test tools) lives in each folder's `helpers/`.

| Script | What it does |
|---|---|
| `scripts/core/build.sh [DIST]` | Fetches CEF on first use, then builds the core and helper into `dist/`. |
| `scripts/core/install.sh [DIST]` | Installs a built core into RetroArch. |
| `scripts/games/package.py FOLDER [OUT] [--route DIR]` | Packs a game folder into a `.cgx`. |
| `scripts/games/install.sh GAME.cgx...` | Copies games into `~/Games/cartidgex` and rebuilds the Cartidgex playlist. |

The helper runs Chromium with headless Ozone, so it needs no X server or display. RetroArch can run on KMS from the console.

Use Debian 13 on x86-64 or ARM64 with Chromium's Linux namespace sandbox and a regular user account. CEF (Chromium Embedded Framework) is a prebuilt Chromium runtime from [Spotify's CEF builds](https://cef-builds.spotifycdn.com/index.html), not something this project compiles. `scripts/core/helpers/fetch-cef.sh` downloads the pinned Linux package for the machine's CPU, checks its SHA-1, and extracts it to `.build/cef`. The build script runs it the first time; the build then packages Chromium's libraries and resources beside the core and helper.

```sh
sudo apt-get install retroarch build-essential cmake ninja-build bzip2 curl xvfb xauth \
  libx11-dev libasound2t64 libatk-bridge2.0-0t64 libgtk-3-0t64 libgbm1 \
  libcups2t64 libnss3 libxss1 libxtst6 libxkbcommon0 libgl1-mesa-dri \
  mesa-vulkan-drivers fonts-dejavu-core rsync binutils python3
```

Build, install the core, then install the sample games:

```sh
scripts/core/build.sh
scripts/core/install.sh
scripts/games/install.sh ../games/*.cgx
```

`dist/` holds `cartidgex_libretro.so`, `cartidgex-host`, the Chromium resources and the sample `../games/*.cgx`. Build on, or for, the target Linux architecture. To try a game without installing anything:

```sh
retroarch -L "$PWD/dist/cartidgex_libretro.so" "$PWD/dist/games/wasm-cube.cgx"
```

Do not launch RetroArch as root or turn Chromium sandboxing off.

`scripts/core/install.sh` copies the core, helper and Chromium runtime to `/usr/local/lib/cartidgex`, links the core into RetroArch's configured core folder and installs its `.info` file. It uses `sudo` only for destinations the current user cannot write. Close RetroArch before replacing the installed core. Install paths come from `retroarch.cfg`; `RETROARCH_CONFIG` points to another config and `CARTIDGEX_PREFIX` changes the engine bundle directory.

### Raspberry Pi

The Pi's source checkout is `/home/basiclines/cartidgex`. Build on the Pi for ARM64; don't copy an x86-64 core from a development computer. For core updates, close RetroArch and run:

```sh
cd /home/basiclines/cartidgex
JOBS=2 scripts/core/build.sh .build/pi-dist
scripts/core/install.sh .build/pi-dist
```

The build folder is `.build/cmake`. Its first build compiles CEF's wrapper library, which takes a while on a Pi 3.

Open RetroArch and choose **Playlists > Cartidgex**, select a game and choose **Run**. On the tested Pi, open RetroArch from the homescreen. Its configured PS3 controller uses the D-pad to move, Circle (RetroPad A) to play a tone, and PS to open the menu.

### Add or update a game

Make a game folder with `manifest.json` at its root and the browser-ready files beside it. For example, `../games/my-game/manifest.json` can point to `app/index.html`. If the folder also holds source files, add `--route app` so only `app/` ships. Then, from this `cartidgex/` folder:

```sh
scripts/games/package.py ../games/my-game --route app   # writes ../games/my-game.cgx
scripts/games/install.sh ../games/my-game.cgx
```

`scripts/games/install.sh` copies the cartridge into `~/Games/cartidgex` (`CARTIDGEX_GAMES` changes it) and rebuilds the playlist, so the game shows up in RetroArch right away. Install the core first. Adding or updating a game doesn't need a core rebuild.

You can package on another computer: copy the single `.cgx` to the Pi (don't unpack it) and run `scripts/games/install.sh` there. Or drop it into `~/Games/cartidgex` and choose **Refresh Playlist** in the Cartidgex playlist options.

For WASM Cube, edit the AssemblyScript under `../games/wasm-cube/assembly/`, then build its `.wasm` asset before packaging:

```sh
cd ../games/wasm-cube
npm install
npm run build
cd ../../cartidgex
scripts/games/package.py ../games/wasm-cube --route app
```

Standalone check without RetroArch (writes Chromium's paint callback, not a desktop screenshot):

```sh
./dist/cartidgex-host ./dist/games/wasm-cube.cgx frame.ppm
```

"Ready" means the page finished loading and at least 500 pixels in the centre of the frame differ clearly from the background. A game that draws its own error box there can pass this check, so use the probe below for real verification.

## Bridge

Each load starts one helper with a fresh private Chromium profile. The helper and core share an anonymous memory file. CEF copies its latest 640 x 360 BGRA paint into one slot; RetroArch takes a snapshot or reuses its last frame. Neither side waits on a video lock. The D-pad and A become CEF key events. CEF captures and mutes its own audio; a bounded stereo ring converts float samples to signed 16-bit PCM at 48 kHz, and only the libretro frontend plays it. From the first key press, an inaudible offset keeps CEF capturing so short sounds aren't clipped.

The core publishes each frame's heartbeat after its input. The helper forwards that input before requesting an external Chromium frame, then requests a second browser frame about 16 ms later to advance compositing. Browser work is bounded to two requests per frontend tick, with a 60 fps paint ceiling; RetroArch still receives 640 x 360 frames at 30 fps. SwiftShader WebGL uses the software compositor (`--disable-gpu-compositing`). Standalone captures retain automatic 30 fps browser scheduling.

When RetroArch stops calling `retro_run` for 250 ms, the helper hides the browser and stops queuing audio. The next frame drops stale audio. Unload closes CEF and reaps the helper's process group; the next load starts with empty buffers. The profile is deleted at exit, so `localStorage` and IndexedDB start empty on every launch: games can't save progress yet. Save states and rewind are not supported. Zip reading uses miniz 3.0.2 (`vendor/miniz`). The libretro header is from `libretro/libretro-common` at `ae22debd425c33fe355ac2e51d9a140d7e8b3fa6`; its license is in `../vendor/libretro/libretro.h`.

Libretro provides a memory-card equivalent: `RETRO_MEMORY_SAVE_RAM`, exposed by `retro_get_memory_data()` and `retro_get_memory_size()`, which RetroArch persists as a per-game `.srm` file. A core can alternatively request `RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY` for its own files. Cartidgex has not connected either option to its games; its save-memory functions currently return null and zero. Saves would live outside the `.cgx`, leaving the cartridge unchanged.

## Results on a Raspberry Pi 3

Debian 13.7 (Cortex-A53), RetroArch 1.20.0, CEF 158.0.6, Xvfb at 640 x 360. CEF rendered through software WebGL (ANGLE/SwiftShader); HDMI output and V3D hardware acceleration were not tested. A temporary UHID pad appeared as joypad 1 through RetroArch's udev driver. The physical controller and the headphone output were not used. The Pi stayed on the network, so a fully offline boot was not tested; the games make no external requests.

| Measurement | Cube Circuit (Three.js) | WASM Cube |
|---|---|---|
| Time to first cube pixels (probe) | 7.7 to 7.8 s | 7.4 s |
| Game-ready in RetroArch (recording run) | 10.6 s | 11.0 s |
| Distinct frames per second, warmed up | 21.8 to 24.3 | 24.6 to 24.7 |
| Right press to cube moved more than 40 px | 0.83 to 0.90 s | 1.03 to 1.24 s |
| Memory in RetroArch (PSS, one sample) | 585 MiB (159 RetroArch + 426 browser group) | 609 MiB (143 RetroArch + 466 browser group) |
| Audio | 3 tone bursts after 3 presses, silent before the first | 3 tone bursts after 3 presses, silent before the first |

- Without any X server (headless Ozone), the same probe passed: 7.0 to 7.3 s to first pixels, 24.3 to 25.6 frames per second and 399 to 409 MiB for the browser group.
- Both entries from the installed `Cartidgex.lpl` were separately launched in RetroArch using `/usr/local/lib/libretro/cartidgex_libretro.so` and the cartridges in `~/Games/cartidgex`, not the staging bundle. With the homescreen's working directory and relevant environment, but temporary null video/audio/joypad drivers, Cube Circuit reached ready in 8.209 s and WASM Cube in 7.790 s. Both kept producing frames and exited without live helpers. The installed-core input/audio/reload probe also passed; the user's configuration, playlist and running homescreen were unchanged.
- This is not a completed TV launch test. The HDMI connector reported `disconnected`, and a separate run with the normal KMS output failed with `[ERROR] [KMS]: Couldn't find a suitable DRM device.` The actual homescreen menu flow, TV picture, physical controller and speaker output still need manual verification with a connected display.
- The 30 fps target was **not** reached on the Pi 3: expect 21 to 25 fresh frames per second. The recording uses a 30 fps timebase.
- Input timing is a synthetic right press to a visible displacement in the core's video callback. It is not physical controller-to-display latency, and the 40 px distance depends on how fast each game moves its cube.
- In the recordings the audio trails the on-screen "TONE" label by about 0.2 s.
- The probe ran three loads in one frontend process (Cube Circuit, WASM Cube, Cube Circuit again). Each one produced PCM on A, was silent after a simulated pause and resume, and left no live process in the helper group after unload. The four broken cartridges above each showed their message and unloaded cleanly. No RetroArch, CEF helper or Xvfb process remained after the probe or the recordings.

Mutation check: with the error message disabled in `core.cpp`, the probe fails with `no on-screen error containing 'Not a valid .cgx'` (the player only sees "Browser stopped"). The check passes with the code restored.

## Snake 3D engine comparison

The same Snake game, built four ways to compare developer experience and speed. Each pill recolors the whole scene, and the snake's cubes rotate slightly as they move. The D-pad steers and A restarts.

| Cartridge | Rules | Rendering |
|---|---|---|
| `snake-three` | JavaScript | Three.js |
| `snake-babylon` | JavaScript | Babylon.js |
| `snake-bevy-three` | Bevy ECS (Rust to WASM) | Three.js |
| `snake-bevy` | Bevy (Rust to WASM) | Bevy |

`../games/shared/snake/` holds the JavaScript rules, HUD, sounds and Three.js view. `../games/shared/snake-ecs/` holds the same rules as a Rust `bevy_ecs` crate. Each variant adds only its engine glue.

### Build a variant

The JavaScript variants only need Node. The Rust variants also need rustup (`../games/rust-toolchain.toml` pins Rust 1.97.1 and the wasm32 target) and `cargo install wasm-bindgen-cli --version 0.2.130`. `wasm-opt` comes from npm.

```sh
cd ../games/snake-bevy-three
npm install
CARGO_BUILD_JOBS=4 npm run build    # writes app/build/
cd ../../cartidgex
scripts/games/package.py ../games/snake-bevy-three --route app
scripts/games/install.sh ../games/snake-bevy-three.cgx
```

### Results on the Pi 3

Same Pi as above. Each variant was measured headless through the core's libretro callbacks, with injected presses. Press timings start at a Right press, and the first recolor also includes about 0.5 s of game time for the snake to reach the pill.

| | Three.js | Babylon.js | Bevy ECS + Three.js | Full Bevy |
|---|---|---|---|---|
| `.cgx` size | 137 KB | 469 KB | 282 KB | 6.95 MB |
| Ready after load | 7.5 to 8.5 s | 9.7 s | 7.5 s | 51 to 55 s |
| Frames per second while moving | 10 to 11.7 | 8.4 | 11 | 2.6 |
| Press to HUD update | 1.25 s | 1.49 s | 1.22 s | 3.7 to 4.9 s |
| Press to first recolor | 2.2 to 2.5 s | 2.5 s | 2.1 s | 4.8 to 6.6 s |
| Memory (browser PSS) | 403 to 424 MiB | 454 MiB | 428 MiB | 528 to 612 MiB |

- **CPU bound:** every variant keeps all four cores busy (about 360%). The Pi 3 draws WebGL on the CPU through SwiftShader. Cube Circuit, with one unlit cube, reaches 22 to 25 fps; Snake's lit materials and extra objects likely explain the drop to about 10.
- **Full Bevy:** not playable on a Pi 3. It loads a 25 MB WASM and runs Bevy's PBR renderer on software WebGL2, which warns about missing GPU features.
- **Unload:** 1.1 to 1.2 s for the Three.js and Babylon.js variants, 4.6 s for Bevy. No helper process was left behind after any load, reload or unload.

### Developer experience

- **Three.js:** smallest bundle (530 KB of JS) and the quickest build.
- **Babylon.js:** a 1.8 MB bundle. Its built-in BRDF texture is a `data:` URL that the cartridge's security policy blocks, so it ships as `app/brdf.png`. Matching Three.js needs linear colors, π-scaled lights and YXZ rotation order.
- **Bevy ECS + Three.js:** Rust rules in a 370 KB WASM, with Three.js drawing. It runs as fast as pure Three.js.
- **Full Bevy:** one language for everything, including the bevy_ui HUD. A release build takes over 4 minutes of cargo plus about 2 minutes of `wasm-opt`. The wasm-bindgen glue captures `AudioContext` when it's imported, so `app/main.js` installs its resume shim first and then imports the glue.

### WASM-4 comparison

`../games/snake-wasm4` is the same Snake drawn flat for the [WASM-4](https://github.com/aduros/wasm4) fantasy console: 160 x 160 pixels, 4 colors per palette, plain Rust with no dependencies. It runs on RetroArch's WASM-4 core with no browser, so it isn't a `.cgx` cartridge. It's here to compare against Chromium, not as a Cartidgex game. The D-pad steers, and either face button (WASM-4 X or Z) restarts.

```sh
cd ../games/snake-wasm4 && cargo build --release   # writes target/wasm32-unknown-unknown/release/snake_wasm4.wasm
```

On the Pi, `wasm4_libretro.so` comes from the libretro buildbot (`nightly/linux/aarch64`), and a `WASM-4` playlist lists `~/Games/wasm4/snake.wasm`. The cartridge is 6.5 KB. With video, audio and frame limits off, RetroArch ran 6,000 frames in 2.3 s (about 2,600 fps), compared with about 10 fps for the Chromium variants.

Two 3D carts run in the same core, also without a browser:

- **`../games/snake-bevy-wasm4`:** the shared Bevy ECS rules (`snake-ecs`) drawn by a small software 3D renderer: perspective floor, dithered shadows, lit rotating cubes and the pill. Bevy's panic text alone would fill WASM-4's 64 KB of memory, so this crate uses nightly Rust to rebuild std with immediate-abort panics. The cart is 275 KB, which RetroArch's core accepts, though the standalone WASM-4 runtime caps carts at 64 KB.
- **`../games/wasm-cube-wasm4`:** the WASM Cube port in AssemblyScript, with 3 dithered shades per face. It's 3.5 KB.

```sh
cd ../games/snake-bevy-wasm4 && cargo build --release   # target/wasm32-unknown-unknown/release/snake_bevy_wasm4.wasm
cd ../games/wasm-cube-wasm4 && npm install && npm run build   # build/cube.wasm
```

The playlist lists them as `~/Games/wasm4/snake-bevy-3d.wasm` and `~/Games/wasm4/wasm-cube-3d.wasm`. Over 3,000 frames with limits off, including startup: flat Snake about 1,870 fps, the cube about 945 fps and Snake 3D about 110 fps.

### Short sounds play in full

CEF only hands audio to the core while the page counts as audible. It starts capturing when a sound begins and stops about 2 s after silence (`AlloyBrowserHostImpl::OnAudioStateChanged`), so the start of each sound after a quiet spell used to be lost. On the first key press, the helper now starts an inaudible -66 dBFS offset that keeps capture on until unload ([0012](adr/0012-keep-audio-capture-on.md)).

Headless probe on the Pi 3, three A presses per run (after 3 s, 6 s later, then 1 s later), measured against a build from the previous commit at a steady 30 Hz:

| | Before | Keep-alive |
|---|---|---|
| Tone reaching the core, presses 1 / 2 / 3 | 74 / 74 to 116 / 226 ms | 226 / 226 / 226 ms (all 24 presses) |
| Capture | stops about 2.2 s after each sound | on from the first press until unload |
| Press to first loud sample, presses 2 and 3 | 0.37 s, only while capture is still on | 0.40 s |
| Cube Circuit fps | 27.1 to 27.5 | 25.8 to 27.2 |
| WASM Cube fps | 29.1 to 29.3 | 29.2 to 29.3 |

The first press still takes 0.6 to 1.7 s to reach the core, about as before, while Chromium opens its audio stream. Its tone now arrives whole. The Snake eat sound wasn't re-measured. The build is staged at `~/cartidgex/.build/keepalive-dist` and not installed yet.

## Reproduce the checks

Install `python3`, `xdotool`, `ffmpeg`, `dbus-daemon` and `xvfb`. The probe drives the core through its libretro entry points and needs no controller:

```sh
dbus-run-session -- xvfb-run -a python3 scripts/core/helpers/probe.py dist             # every dist/games/*.cgx
dbus-run-session -- xvfb-run -a python3 scripts/core/helpers/probe.py dist my-game.cgx # one cartridge
dbus-run-session -- xvfb-run -a -s '-screen 0 800x600x24' \
  bash scripts/core/helpers/record-linux.sh "$PWD/dist" "$PWD/.build/recording" "$PWD/dist/games/wasm-cube.cgx"
```

`record-linux.sh` uses RetroArch's keyboard-to-RetroPad bindings by default. For a real kernel joystick path in a **disposable Linux VM or test machine**, run `bash scripts/core/helpers/record-virtual-pad.sh "$PWD/.build/hid-recording" "$PWD/dist/games/wasm-cube.cgx"`. That fixture needs `/dev/uhid` and `sudo` only to create its temporary controller and grant access to that device node. RetroArch and CEF still run as the normal user. Set `RETROARCH_DIST=/path/to/dist` for a non-default bundle directory and `RETROARCH_CONFIG=/path/to/config` when the test pad is not joypad 0.

### Measure input latency without a display

`scripts/core/helpers/measure-latency.py` drives the real core at a paced 30 Hz, injecting D-pad state through the libretro input callback and observing the core's video callback. It does not run an unthrottled null-video RetroArch session. It excludes physical controller/USB/Bluetooth input, RetroArch's video driver, HDMI and the TV. These are software-path measurements, not button-to-photon measurements.

```sh
# Unchanged sample cartridges and core: first movement of at least 2 pixels.
python3 scripts/core/helpers/measure-latency.py /usr/local/lib/cartidgex .build/latency-baseline \
  --samples 25 --rounds 4 --warmup 5

# Stage timing: use a separate bundle, without replacing the installed core/helper.
cmake --build .build/cmake --target cartidgex-host cartidgex_libretro --parallel 2
cmake --install .build/cmake --prefix "$PWD/.build/latency-dist"
python3 scripts/core/helpers/measure-latency.py .build/latency-dist .build/latency-native-stages \
  --trace --samples 25 --rounds 2 --warmup 5 --cooldown-celsius 60
```

The detector tracks the bright cube's horizontal bounding-box center on the middle row. It rejects runs where idle rotation alone moves that center by 2 pixels. This replaces the old probe's **40-pixel travel time**, which was not first-response latency. A 2-pixel threshold can still add a sampling frame; the result is an onset estimate rather than an exact first-photon timestamp. This detector is specific to the two sample cubes, not arbitrary games.

Both modes use unchanged cartridges. `--trace` sets `CARTIDGEX_TRACE_INPUT=1` for the separately built core/helper. They log native key delivery, accepted CEF pixel copies and libretro video submissions. Frame counters correlate the responding pixels with the matching CEF copy; all timestamps use Linux `CLOCK_MONOTONIC`. Tracing is off in normal use. It separates input polling, helper handoff, browser-to-paint and paint-to-video intervals, plus both pixel-copy durations. **Browser-to-paint includes input dispatch, JavaScript, rendering and compositing; it cannot split those costs.** Copy durations are inside the intervals, not additional latency to add on top.

An earlier experiment drew timing markers inside each game's canvas. That changed the workload substantially: Three.js median rose from about 154 ms to 608 ms, and WASM from 117 ms to 146 ms, in separately collected runs. Those marker results are **not valid estimates of the original games' latency or bottleneck proportions**. The marker code was removed; raw experiment data is retained separately.

Runs warm up before measuring, vary the input phase within the 30 Hz cycle and alternate game order between rounds. Each input is released after its response, then a settling interval precedes the next press. Reports include individual samples, median, nearest-rank p95, maximum, callback rate, CPU temperature/frequency and available-memory snapshots. `fresh_fps` counts changes in the sampled pixel row, so it is only a lower-bound image-change rate. The core's `after ready` log counts distinct submitted paint frames. `--cooldown-celsius 60` waits for the Linux CPU thermal sensor before each run, without changing the governor or cooling settings; it fails if cooling takes more than ten minutes. Temperature and frequency are before/after snapshots, not continuous monitoring.

Results are written to `results.json` and `samples.csv`, with binary/cartridge hashes, native logs and before/after canvas captures. A fresh output directory is required. `--disable-input` should fail with a response timeout despite the cube continuing to rotate. `--input-delay-ms 250` withholds input from the core for 250 ms; that delay should appear in injection-to-input-read, while the later stages remain measurable. Neither control changes a cartridge or installed file.

#### Initial Pi measurements

Unchanged installed core/helper and cartridges; 100 presses per game across four alternating rounds, five-second warmup, 30 Hz harness:

| Game | Median | p95 | Maximum |
| --- | ---: | ---: | ---: |
| Cube Circuit (Three.js) | 154.295 ms | 324.409 ms | 420.540 ms |
| WASM Cube | 116.606 ms | 131.869 ms | 134.260 ms |

Input polling contributed medians of 15.806 ms and 15.064 ms respectively. The two games share the input bridge but have different renderers; this is not a general JavaScript-versus-WASM benchmark. Three.js had a longer, less consistent software response on this Pi. The initial series warmed from 53.2 C to 81.7 C; the last snapshot reported `throttled=0x20002` (current and historical Arm-frequency capping). These are warmed-machine observations, not thermally controlled comparisons.

A follow-up waited for the CPU to cool below 60 C before every run, with 50 new presses per game and the same unchanged binaries/cartridges:

| Game | Median | p95 | Maximum |
| --- | ---: | ---: | ---: |
| Cube Circuit (Three.js) | 129.272 ms | 365.278 ms | 391.094 ms |
| WASM Cube | 117.633 ms | 162.003 ms | 263.094 ms |

These runs began at 56.9-59.6 C and ended at 75.2-78.4 C. Every before/after frequency-cap snapshot was historical-only (`0x20000`), not currently capped. The difference in medians varied between runs; **Three.js's longer occasional stalls persisted after cooling**. Cooling was between runs, not temperature regulation during gameplay. Do not combine the two series into one thermally uniform sample.

The harness delivered about 30 callbacks/s in every run, but some repeated an older picture. Distinct delivered paint frames ranged from 21.6-24.5 fps for Three.js and 27.1-27.8 fps for WASM in the initial series; the cooled series ranged from 23.7-26.8 and 19.3-25.3 fps respectively. Averages across whole runs, including settling, are not input latency and should not be used as a substitute for the response measurements.

#### Native stage measurements

The separate tracing build collected another 50 presses per game, with the same 60 C cooldown rule. Values below are **median / p95**, in milliseconds:

| Interval | Three.js | WASM |
| --- | ---: | ---: |
| Injected state to core input read | 17.896 / 29.416 | 18.627 / 28.720 |
| Core input read to CEF key send | 1.873 / 3.509 | 1.984 / 4.852 |
| CEF key send to responding paint | 118.023 / 312.170 | 95.494 / 127.326 |
| Responding paint to video callback | 13.323 / 25.241 | 10.079 / 22.681 |
| Total | 153.577 / 366.892 | 131.331 / 166.741 |

These intervals sum to the total for every individual sample; their medians and percentiles need not sum. The browser-to-paint interval accounted for 82.0% of accumulated Three.js latency and 77.1% of WASM latency in these **traced runs**. CEF pixel-copy medians were 1.594 ms and 1.106 ms; core-copy medians were 1.923 ms and 1.965 ms. Both copies are already included in paint-to-video above.

Native tracing avoids changing game rendering, but it is not zero-overhead: total medians were 24.305 ms and 13.698 ms higher than the separately collected cooled baseline. Run-to-run variation and tracing effects are not isolated here. The local trace-to-Python-callback medians were only 0.191 ms and 0.185 ms, but that does not measure the tracing effect on the whole pipeline. Use untraced totals for the games' response estimate and native stages to choose the next experiment, not to promise an exact achievable reduction.

These initial measurements pointed to **browser/render scheduling and queued frames**, especially Three.js's long tail, rather than the much smaller helper handoff and pixel-copy costs. They did not distinguish JavaScript work from SwiftShader rendering or Chromium compositing. No optimization or sound fix had been applied at that measurement checkpoint.

The final harness passed both controls for both games: disabled input timed out while rotation continued, and the 250 ms withholding control measured 257.180-280.371 ms before the first true input read across ten presses, including the 30 Hz polling wait. Tracing-on and tracing-off builds rendered both games and unloaded without live helper processes. The installed core, helper, cartridges and playlist stayed unchanged; no RetroArch configuration or homescreen changes were made.

Raw Pi datasets remain under `.build/latency-baseline`, `.build/latency-cooled-baseline`, `.build/latency-native-stages` and `.build/latency-native-controls`. The discarded marker experiment remains separate under `.build/latency-stages`; do not confuse it with the native-stage results. Copies of the datasets are also retained in the Copilot session's files.

#### Latency reduction experiment

The target was at least 50% lower median and p95 latency for both games against the cooled baseline above. **WASM meets both targets. Three.js meets the p95 target, but not the median target: the overall 50% goal is not yet achieved.**

The retained changes are input-synchronized external browser frames and software compositing, described under Bridge. The games, controller mapping, measurement algorithm, 640 x 360 resolution and 30 Hz frontend cadence are unchanged. Fifty new presses per game used the same two alternating rounds, five-second warmup and 60 C cooldown gate:

| Game | Median before -> after | Median reduction | p95 before -> after | p95 reduction |
| --- | ---: | ---: | ---: | ---: |
| Three.js | 129.272 -> 92.519 ms | 28.43% | 365.278 -> 129.713 ms | 64.49% |
| WASM | 117.633 -> 48.285 ms | 58.95% | 162.003 -> 64.905 ms | 59.94% |

Three.js needs a median at or below **64.636 ms** to pass the remaining target. Its maximum in this series was 131.366 ms; WASM's maximum was 65.101 ms. Distinct delivered frame rates were 27.0-28.1 fps and 29.9-30.0 fps respectively, while callbacks remained at 30 Hz. Start/end temperature snapshots were 58.0-60.1 C / 63.9-70.9 C, with no current frequency-cap flag at those snapshots. These are repeated software-path measurements, not physical controller-to-display measurements.

A separate five-press trace per game still found a median 58.496 ms from key send to the responding Three.js paint, compared with 23.528 ms for WASM. This includes browser input dispatch and the entire graphics pipeline; it is not a pure JavaScript execution time. The remaining WebGL delay has not been removed.

Experiments with more browser ticks, shorter compositor deadlines, alternate compositor switches, direct JavaScript input, a desynchronized WebGL context, explicit GL completion and batched cube materials did not achieve the missing reduction. Those changes were discarded. The existing Mesa software renderer was also tried; Chromium rejected its WebGL 2 context as blocklisted. No blocklist or sandbox bypass was added. The Pi's native VC4 driver exposes OpenGL ES 2.0, while the bundled Three.js release requires WebGL 2, so switching to native GPU rendering is not a drop-in replacement for this demo.

Movement, captured button-triggered PCM, pause/resume, repeated load/unload and visible malformed-cartridge errors passed the existing probe. A disabled-input control still timed out, and the renderer retained `NoNewPrivs=1` and `Seccomp=2`. Physical audio output was not changed or repaired.

The candidate remains staged in `/home/basiclines/cartidgex/.build/latency-opt-dist`; it has **not** replaced the installed core or games. Final samples and traces are in `.build/latency-opt-final` and `.build/latency-opt-final-trace`, with discarded experiments in the other `.build/latency-opt-*` directories and copies in the session's `files/latency-optimization/`. To repeat without touching the installation:

```sh
python3 scripts/core/helpers/measure-latency.py .build/latency-opt-dist .build/latency-optimized-recheck \
  --samples 25 --rounds 2 --warmup 5 --cooldown-celsius 60
```

## Not in scope

GPU-buffer sharing, arbitrary website compatibility, full browser Gamepad API support, save states, rewind, cross-platform packaging and handheld support.
