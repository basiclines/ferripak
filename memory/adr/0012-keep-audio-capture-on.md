# Keep CEF audio capture on with an inaudible offset

**Status:** Superseded by [0015](0015-flat-workspace-and-platform-targets.md). Historical Chromium implementation.

## Context

Game audio reaches RetroArch through CEF's audio capture ([0007](0007-audio-through-retroarch.md)). CEF starts capture only when the page turns audible, and stops it after 2 s of silence (`OnAudioStateChanged` and `kRecentlyAudibleTimeout` in CEF's `alloy_browser_host_impl.cc`). Restarting takes long enough that the start of each sound is lost. On the Pi 3, a 226 ms tone reached the core as 74 to 116 ms after a quiet spell, and short sounds like Snake's eat blip could vanish ([game audio](../features/game-audio.md)).

Chromium counts a page as audible above -72.25 dBFS (`kSilenceThresholdDBFS` in `services/audio/output_stream.cc`).

## Decision

When a page finishes loading, the helper injects a small script with `ExecuteJavaScript` (`keep_audio_capture` and `OnLoadEnd` in `cartidgex/src/host.cpp`). On the first key press, it starts its own `AudioContext` with a constant offset of 0.0005, about -66 dBFS. That's inaudible, but loud enough that CEF never stops capturing. The script reruns on every page load, including after a reset.

It waits for a key press because Chromium's autoplay policy blocks audio before one. A prototype that started at load got `The AudioContext was not allowed to start` and only ran after the first press anyway.

## Rejected alternatives

- `--autoplay-policy=no-user-gesture-required`: would start capture at load, before the first press. It would also let games play sound before any press, which 0007 rules out.
- Patching CEF to keep capture open: needs a custom Chromium build instead of the pinned prebuilt one ([0001](0001-pinned-prebuilt-cef.md)).

## Consequences

- Every sound after the first press reaches RetroArch in full. All 24 probe presses delivered the whole tone.
- Capture and Chromium's audio rendering run nonstop after the first press, even when the game is silent. On the Pi 3, Cube Circuit dropped from about 27.2 to 26.2 fps. WASM Cube didn't change.
- RetroArch receives a constant offset of about 16 in 16-bit samples. It's inaudible.
- The ring no longer drains during silence. If RetroArch runs slower than 30 Hz, a backlog builds up to the ring's 171 ms. At a steady 30 Hz, presses took 0.40 s to reach the core, against 0.37 s before.
- Unload now logs `CEF audio: Socket closed unexpectedly`, because capture is still on when the browser closes. It's harmless.
- The first sound of a session still starts late while Chromium opens its audio stream.
- Keep the offset above -72.25 dBFS and start it only on a key press.

## Parity

- **Raspberry Pi:** measured with the headless probe ([README](../chromium-poc.md#short-sounds-play-in-full)). The build is staged at `~/cartidgex/.build/keepalive-dist` and not installed yet. Speaker output is untested.
- **x86-64 desktop:** not measured yet.
