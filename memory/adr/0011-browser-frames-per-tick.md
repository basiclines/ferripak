# Drive browser frames from the RetroArch tick

**Status:** Superseded by [0015](0015-flat-workspace-and-platform-targets.md). Historical Chromium implementation.

## Context

Headless measurements on the Pi 3 found that most input latency was between the key event and the next browser paint ([0008](0008-software-rendering-headless.md)). With Chromium on its own 30 fps timer, input often waited for an unrelated frame. The goal was 50% lower median and p95 latency for both sample games.

## Decision

When attached to the core, the helper uses external begin frames. On each RetroArch tick it forwards input first, then requests a browser frame, then a second one about 16 ms later (`browser_frames_per_tick = 2` in `cartidgex/src/host.cpp`). The paint ceiling is 60 fps, while RetroArch still receives 30 fps. SwiftShader WebGL uses Chromium's software compositor (`--disable-gpu-compositing`). Standalone captures keep Chromium's own 30 fps timer.

## Rejected alternatives

All tried on the Pi and discarded because they didn't add the missing reduction:

- More browser frames per tick and shorter compositor deadlines.
- Other compositor switches.
- Direct JavaScript input.
- A desynchronized WebGL context, explicit GL completion and batched cube materials.

## Consequences

- WASM Cube median fell from 117.6 to 48.3 ms (59%) and p95 from 162.0 to 64.9 ms.
- Cube Circuit (Three.js) median fell from 129.3 to 92.5 ms (28%) and p95 from 365.3 to 129.7 ms. Its median misses the 50% goal.
- More browser work per tick, bounded to two frame requests.
- These are software-path numbers, not button-to-screen latency.

## Parity

- **Raspberry Pi:** the installed engine predates this change. The new build is staged at `~/cartidgex/.build/latency-opt-dist` and not installed yet.
