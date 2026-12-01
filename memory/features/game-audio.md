# Game audio

> Historical Chromium feature, retired by [0015](../adr/0015-flat-workspace-and-platform-targets.md). See [native games](native-games.md) for current behavior.

`#play`

## Problem
Players want to hear the game through RetroArch's sound output, with its volume and mute, and never twice.

## Solution
Games make sound with normal Web Audio. Chromium hands the audio to the core instead of the speakers, and RetroArch plays it ([0007](../adr/0007-audio-through-retroarch.md)). Sound starts after the first button press, as browser autoplay rules require. From that press, an inaudible signal keeps Chromium's capture on, so short sounds play in full ([0012](../adr/0012-keep-audio-capture-on.md)). In both sample games, A plays a tone.

## Touchpoints
- [Controller input](controller-input.md) provides the first press. [Session lifecycle](session-lifecycle.md) covers pause and unload. [Game runtime](game-runtime.md) tells game makers when to create the `AudioContext`.
- Source: `OnAudioStreamPacket`, `keep_audio_capture` and `OnLoadEnd` in `cartidgex/src/host.cpp`, and the audio block at the end of `retro_run` in `cartidgex/src/core.cpp`.

## Rules
```text
Output
├─ Game sound plays only through RetroArch
└─ Chromium never plays to the system directly
Start
└─ No sound before the first button press
Short sounds
└─ After the first press, every sound plays in full, even after a long silence
Pause and resume
├─ Paused → sound stops and nothing queues up
└─ Resumed → no burst of old sound
Failure or unload
└─ Browser stopped or game unloaded → silence, no stuck tone
```

## Parity
- **Raspberry Pi 3:** CEF's capture lifecycle used to clip short sounds: a 226 ms tone arrived as 74 to 116 ms after a quiet spell, and Snake's eat sound reached RetroArch in only 1 of 3 runs. With the keep-alive, the headless probe received the whole tone on all 24 presses. That build is staged, not installed, and the Snake eat sound wasn't re-measured. The user heard no sound from the installed setup, and speaker output on the Pi is untested.
- **x86-64 desktop:** no recorded results yet.

## FAQ
- **Why is the first press silent in some games?** It's the press that unlocks audio. Games create their `AudioContext` then.
- **Is there audio delay?** In recordings the tone trails the on-screen "TONE" label by about 0.2 seconds.
- **Does RetroArch's volume work?** Yes. Game audio goes through RetroArch's driver like any core.
- **What format is it?** Stereo, 48 kHz, 16-bit.
- **Is the output ever truly silent?** Not after the first press. A constant -66 dBFS offset keeps capture on. It's far below hearing.

## Acceptance criteria
- Pressing A plays a tone from RetroArch's selected audio output.
- Pressing A again after several seconds of silence plays the whole tone, with no clipped start.
- No sound plays before the first press.
- Muting RetroArch silences the game.
- Pausing stops the sound, and resuming doesn't replay old sound.
- Closing the game leaves no sound playing.
