# Play browser audio only through RetroArch

**Status:** Superseded by [0015](0015-flat-workspace-and-platform-targets.md). Historical Chromium implementation.

## Context

RetroArch owns the audio device, volume and mute. If Chromium also played sound directly, players would hear it twice or outside RetroArch's control. The brief also required a button press before demo audio starts.

## Decision

The helper registers a `CefAudioHandler` for stereo 48 kHz in 480-frame buffers. While capture is active, CEF mutes its own output. The helper converts float samples to 16-bit and writes them to the shared ring ([0003](0003-shared-memory-channel.md)). `retro_run` hands 1600 frames per call (one 30 fps frame of audio) to RetroArch, padding with silence when the ring is short.

While paused, the helper drops new samples. On resume, the core skips anything left in the ring. Games create their `AudioContext` only after a button press, following browser autoplay rules.

## Rejected alternatives

None found.

## Consequences

- One audio path: RetroArch's driver, volume and mute apply to games.
- No duplicate playback and no sound after pause or unload.
- In recordings the sound trails the on-screen "TONE" label by about 0.2 seconds.
- Games can't make sound before the first button press.

## Parity

- **Raspberry Pi:** the probe captures PCM in RetroArch after each press, but the user heard no sound from the installed setup. CEF's capture lifecycle clipped short sounds; [0012](0012-keep-audio-capture-on.md) keeps capture on. Speaker output is still untested ([game audio](../features/game-audio.md)).
