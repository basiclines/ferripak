# Controller input

> Historical Chromium feature, retired by [0015](../adr/0015-flat-workspace-and-platform-targets.md). See [native games](native-games.md) for current behavior.

`#play`

## Problem
Players want to control a web game with their controller, as they would any RetroArch game.

## Solution
Use the D-pad to move and A to act. RetroArch reads the controller as a RetroPad, and the core turns the five buttons into keyboard events for the page: the D-pad becomes the arrow keys and A becomes Space ([0006](../adr/0006-retropad-as-keyboard.md)). Both sample games move the cube with the D-pad and play a tone on A.

## Touchpoints
- [Game runtime](game-runtime.md) tells game makers which keys to read. [Game audio](game-audio.md) starts on the first A press.
- Source: the button loop in `retro_run` in `cartidgex/src/core.cpp`, and `Game::update` in `cartidgex/src/host.cpp`.

## Rules
```text
D-pad
├─ Press → matching arrow key down
└─ Release → matching arrow key up
A button
├─ Press → one Space tap (down then up)
└─ Several presses within one frame → at least one tap arrives
Player and buttons
├─ Only player 1 (port 0) is read
└─ Other buttons and analog sticks do nothing
Pause
└─ RetroArch paused → held keys are released and presses are ignored
```

## Parity
No known differences. Physical button names depend on RetroArch's controller profile. On the tested Pi's PS3 pad, Circle is RetroPad A and PS opens the menu.

## FAQ
- **Does the game see a gamepad?** No. It sees a keyboard. The browser Gamepad API isn't supported.
- **How fast does input react?** Median software-path latency on the Pi is about 118 to 129 ms with the installed build, and 48 to 93 ms with the current source ([0011](../adr/0011-browser-frames-per-tick.md)). These numbers exclude the controller and the TV.
- **Why does WASM Cube feel faster than Cube Circuit?** Both share the same input path but use different renderers. In traces, the step from key to painted frame took a median 58 ms for Cube Circuit's WebGL versus 24 ms for WASM Cube.
- **Can I remap buttons?** Use RetroArch's input remapping. The core only sees the RetroPad.

## Acceptance criteria
- Holding a D-pad direction moves the cube that way until released.
- Each A press plays one tone, even with quick taps.
- Buttons pressed while RetroArch's menu is open don't reach the game, and nothing stays stuck after resuming.
