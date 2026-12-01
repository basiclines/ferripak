# Performance snapshot

`#setup`

## Problem

Players and game makers need realistic expectations for smoothness, loading and memory, without mistaking an uncapped harness run for TV performance or a promise of instant startup.

## Solution

Use the latest retained measurements below alongside the [built-in game catalogue](built-in-games.md). This snapshot was assembled on 2026-12-01 from existing evidence, not a new benchmark run. It is the latest retained result for each workload, not one controlled comparison across all games.

### Raspberry Pi 3

Linux ARM64 with native GLES2 rendering. The Pi figures were recovered from `eeecceb:README.md`; that summary did not retain exact run timestamps or every environment detail. Snake FX's renderer record identifies 640x360 and Mesa 26.2.7 on VC4 V3D 2.1.

The following baseline ran headless and uncapped, with three loads of 600 frames each and a RetroArch-like presentation of every frame:

| Cartridge | FPS | Ready: first load, then reloads | Memory as reported |
| --- | --- | --- | --- |
| Test cartridge `.wasm` | 61 | 99 ms; 32 ms | 70 MB PSS; 81 MB peak |
| Test cartridge `.aot` | 136-149 | 77 ms; 18-23 ms | 70 MB PSS; 81 MB peak |
| WASM Cube `.wasm` | 164-172 | 99 ms; 36-53 ms | 71 MB PSS; 82 MB peak |
| WASM Cube `.aot` | 170-173 | 95 ms; 30-45 ms | 71 MB PSS; 82 MB peak |

The test cartridge computes a Mandelbrot every frame; its AOT improvement is not a general multiplier for all games. The cube is mostly GPU work. Memory levelled off after the third load, and injected input appeared on the frame it was held. This is not a physical controller-to-display latency measurement.

Later 600-frame headless `.aot` observations:

| Game and workload | FPS |
| --- | --- |
| Snake 3D FX Low | 108.3 |
| Snake 3D FX Medium | 79.0 |
| Snake 3D FX High | 68.7 |
| Slipstream, eight ships | 56.7-58.8, about 60 in steady state |
| Slipstream 3D Low, eight ships | 57.3-57.5 |
| Slipstream 3D Low, solo | 73.3 |
| Slipstream 3D Medium, eight ships | 47.7 |
| Slipstream 3D High, eight ships | 42.3 |

The Slipstream observations include the one-time track build: about 450 ms first ready, 200-230 ms on reload, 85-87 MB peak memory and two GPU jobs per frame without bloom. The source does not identify a PSS/RSS breakdown for that peak.

Snake FX's [renderer evidence](../adr/0014-raylib-in-wasm-for-rustro-games.md#measurements) reports about 352-370 ms ready and 82.6 MB peak memory. Separately, Low/Medium/High held 60.0 FPS in real RetroArch at a 640x360 internal resolution; those short frontend runs are not long-session guarantees. Desktop Ultra/4K was not validated on the Pi.

### Apple Silicon: latest retained packaged-game check

Recorded on 2026-12-01 on an Apple M4 Max, macOS 27.2.1, native RetroArch 1.22.2 and bundled MoltenVK 1.3.0. Snake 3D FX used `.wasm`, Ultra and native 3840x2160 rendering:

| Workload | Uncapped FPS | Ready |
| --- | --- | --- |
| Normal package, two headless loads of 60 frames | 114.5-119.0 | 359.9 ms first load; 58.3 ms reload |

That short check did not record its own memory figures in the retained summary. The earlier three-load, 600-frame capture series and its separate RSS/physical-footprint figures remain in [0016's Ultra/4K proof](../adr/0016-macos-apple-silicon-target.md#ultra-and-native-4k-follow-up). Different run lengths, scene activity, captures and cache conditions are not a controlled comparison.

The frontend capture proves the game rendered upright at native 4K. The FPS above measures offscreen core-plus-submit work, not windowed RetroArch FPS; warmed-cache observations are not cold-start promises.

### Historical comparisons

The [Chromium POC archive](../chromium-poc.md) retains the browser-era cube, Snake, WASM-4 and input-latency experiments, including their limitations. [0013](../adr/0013-rustro-native-wasm-core.md) preserves the native transition and early timings; [0014](../adr/0014-raylib-in-wasm-for-rustro-games.md#measurements) preserves renderer comparisons, including games no longer shipped. Those workloads and revisions differ from the snapshot above.

## Touchpoints

- [Development: headless harness](../../DEVELOPMENT.md#headless-harness): current reproduction commands.
- [Harness output definitions](../../harness/README.md#what-it-prints): timing, memory and audio fields.
- [Historical evidence index](../../ADR.md#historical-evidence): earlier decisions and experiments.
- Sources: Pi summary in `eeecceb:README.md`; renderer evidence in `memory/adr/0014-raylib-in-wasm-for-rustro-games.md`; Mac proof in `memory/adr/0016-macos-apple-silicon-target.md`, as retained at `f1da99d`.

## Rules

```text
Read a result
  Headless uncapped FPS -> rendering headroom, not the frontend's delivered FPS
  Ready time -> load to the harness's first frame; may include a loading screen
  Input callback response -> not physical controller-to-display latency
Compare
  Different workloads, caches or capture settings -> do not claim a controlled speedup
  Linux PSS, peak RSS and macOS physical footprint -> retain their distinct labels
Update
  New recorded measurements -> replace the relevant latest snapshot with its source and conditions
  Missing dates or metric details -> say they were not retained, rather than invent them
  Earlier experiments -> retain their evidence in ADRs or the historical archive
```

## Parity

Pi measurements describe Linux ARM64/GLES2 and include `.aot`; Mac measurements describe the experimental Vulkan/Metal bytecode path. Mac AOT and broader game/frontend parity remain unverified. No equivalent native x86-64 measurements are recorded.

## FAQ

- **Will these games always reach the listed FPS?** No. Scene complexity, thermal state, frontend work and hardware affect the result.
- **Can Linux and Mac memory numbers be compared directly?** No. PSS, peak RSS and physical footprint count different allocations.
- **Does a fast ready time mean instant gameplay?** No. The first frame may be a loading screen, and first-frame setup or cold caches can add work.

## Acceptance criteria

- A reader can identify the hardware, workload, units and source of each retained snapshot, including explicitly missing details.
- Pi AOT and experimental Mac bytecode results remain clearly separated.
- Readers can distinguish measured headroom from observed frontend FPS and find current reproduction commands without following retired browser instructions.
