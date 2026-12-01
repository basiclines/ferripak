# Map the RetroPad to keyboard events

**Status:** Superseded by [0015](0015-flat-workspace-and-platform-targets.md). Historical Chromium implementation.

## Context

Games need controller input. Full browser Gamepad API support was out of the POC scope, and most simple web games already read the keyboard.

## Decision

`retro_run` reads the D-pad and A of joypad port 0 every frame and stores them in the shared button mask ([0003](0003-shared-memory-channel.md)). The helper sends CEF key events when they change:

- Left, Right, Up and Down become the arrow keys, pressed and released with the button.
- A becomes Space. When the press counter changes, the helper sends one Space down and up, so a quick tap between frames isn't lost.
- While paused, held buttons are released and presses are ignored.

## Rejected alternatives

- Browser Gamepad API: out of the POC scope.
- Injecting input directly into JavaScript: tried during latency work and discarded, because it didn't reduce latency ([0011](0011-browser-frames-per-tick.md)).

## Consequences

- Any keyboard-driven web game works without a bridge library.
- Only five buttons, one player, no analog sticks and no key repeat.
- Games must listen to `keydown` and `keyup`, and treat Space as a tap.
- Adding buttons means changing the core's button list, the helper's key map and the docs together.

## Parity

No known divergence. Physical button names depend on RetroArch's controller profile, for example Circle is RetroPad A on the Pi's PS3 pad.
