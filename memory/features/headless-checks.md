# Headless checks

> Historical Chromium feature, retired by [0015](../adr/0015-flat-workspace-and-platform-targets.md). See [the current harness](../../harness/README.md).

`#setup`

## Problem
Developers need to know a build actually plays games, with input, sound, reloads and timing, on a machine with no screen or controller attached.

## Solution
Scripts in `cartidgex/scripts/core/helpers/` drive the real core through its libretro entry points, with fake input and no display. The probe checks every cartridge end to end. The latency script measures software-path input latency. Recording scripts capture short videos. Setting `CARTIDGEX_TRACE_INPUT` adds timestamped traces to the core and helper. The [shared harness](../../harness/README.md) also plays Cartidgex, with scripted input, screenshots and real-time pacing. Commands live in the README's [Reproduce the checks](../chromium-poc.md#reproduce-the-checks).

## Touchpoints
- Checks the promises in [Play a cartridge](play-cartridge.md), [Controller input](controller-input.md), [Game audio](game-audio.md), [Session lifecycle](session-lifecycle.md) and [Cartridge errors](cartridge-errors.md).
- Source: `probe.py`, `measure-latency.py`, `record-linux.sh`, `record-virtual-pad.sh` and `virtual-pad.py` in `cartidgex/scripts/core/helpers/`, plus `harness/headless.sh`, shared with Rustro.

## Rules
```text
Probe
├─ Each cartridge → cube visible, right moves it 40 px, no sound before A, sound after A
├─ Pause, then resume → frames change again, no stuck audio
├─ Load, unload, reload → no helper process left behind
└─ Broken cartridges → the matching on-screen message
Latency
├─ Paced 30 Hz input, warmup, varied input phase, alternating game order
├─ --cooldown-celsius → waits for the CPU to cool before each run
└─ --disable-input and --input-delay-ms → check the detector itself
```

## Parity
- **Raspberry Pi 3:** every recorded result comes from the Pi.
- **x86-64 desktop:** the same scripts apply, but no results are recorded yet.
- The virtual pad fixture needs `/dev/uhid` and `sudo`, so use it only on a disposable test machine.

## FAQ
- **Is this button-to-screen latency?** No. It excludes the controller, RetroArch's video driver and the TV.
- **Does tracing slow things down?** Yes. On the Pi, traced totals were 14-24 ms higher than untraced. Use untraced runs for totals and traced runs to find the slow step.
- **Does it work for any game?** The probe does. The latency detector only understands the two sample cubes.

## Acceptance criteria
- The probe prints one result line per sample cartridge load, with startup, latency and memory, plus one on-screen error per broken cartridge.
- A failed check stops the probe with the reason.
- A latency run writes `samples.csv` and `results.json` with median and p95.
- After unload, no helper process remains.
