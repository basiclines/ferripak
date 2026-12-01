# Render in software, without a display server

**Status:** Superseded by [0015](0015-flat-workspace-and-platform-targets.md). Historical Chromium implementation.

## Context

The bundled Three.js needs WebGL 2. The Pi 3's VC4 GPU exposes only OpenGL ES 2.0, and Chromium blocklists Mesa's software WebGL 2. The Pi's homescreen runs RetroArch on KMS with no X server, and early tests needed Xvfb just to start Chromium.

## Decision

The helper always starts Chromium with:

- `--ozone-platform=headless`: no X server or display needed.
- `--use-gl=angle --use-angle=swiftshader`: WebGL 1 and 2 on the CPU through SwiftShader.
- `--disable-gpu-compositing` and `--force-device-scale-factor=1`.

The same switches apply on every machine.

## Rejected alternatives

- Native VC4 GPU: no WebGL 2, so the Three.js demo can't run on it as is.
- Mesa software rendering: Chromium blocklists its WebGL 2 context. No blocklist bypass was added.
- Xvfb or another X server: the first approach. It added a process to manage and didn't fit KMS.

## Consequences

- One rendering path that works the same everywhere, including from the console on KMS.
- Rendering costs CPU. On the Pi 3 it limits Three.js to about 21 to 28 fresh frames per second and is most of the input latency ([0011](0011-browser-frames-per-tick.md)).
- Chromium logs a SwiftShader deprecation warning. A future Chromium may need a new path.
- GPU acceleration is future work and must not weaken the sandbox ([0005](0005-keep-chromium-sandbox.md)).

## Parity

- **x86-64 desktop:** uses SwiftShader too, so any GPU stays idle.
- **Raspberry Pi:** SwiftShader is the only working WebGL 2 path, and its speed sets the frame rate.
