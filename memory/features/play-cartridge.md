# Play a cartridge

> Historical Chromium feature, retired by [0015](../adr/0015-flat-workspace-and-platform-targets.md). See [native games](native-games.md) for current behavior.

`#play`

## Problem
Players want to start a web game from RetroArch like any other game, on a TV or a desktop, with no browser window and no internet connection.

## Solution
Open **Playlists > Cartidgex**, pick a game and choose **Run**. Loading a `.cgx` with the Cartidgex core through **Load Content** or `retroarch -L` works too. RetroArch shows "Starting local game..." while Chromium starts in the background. The game then appears in RetroArch's own picture at 640 x 360.

## Touchpoints
- [Install games](install-games.md) puts games in the playlist. [Controller input](controller-input.md), [Game audio](game-audio.md) and [Session lifecycle](session-lifecycle.md) continue the session. [Cartridge errors](cartridge-errors.md) covers failed starts.
- Source: `retro_load_game` and `retro_run` in `cartidgex/src/core.cpp`, `main` in `cartidgex/src/host.cpp`, `cartidgex/cartidgex_libretro.info`.

## Rules
```text
Start a game
├─ Valid .cgx and installed engine → "Starting local game..." then the game's picture
├─ While Chromium starts → RetroArch keeps running and shows a dark placeholder frame
└─ Anything goes wrong → an on-screen reason, never an external window
Picture
├─ Always 640 x 360 at a 30 fps frontend rate
└─ Browser slower than 30 fps → the last picture repeats, RetroArch never stalls
Network
└─ No request leaves the machine; every asset comes from the cartridge
```

## Parity
- **Raspberry Pi 3:** first pixels after about 7 to 8 seconds and a playable game after about 8 to 11 seconds. The installed build delivers 21 to 25 fresh frames per second, and the current source measured 27 to 30.
- **x86-64 desktop:** no recorded measurements yet.
- TV output over HDMI on the Pi is untested.

## FAQ
- **Why does it take several seconds to start?** Each load boots a fresh Chromium ([0002](../adr/0002-chromium-helper-process.md)). Startup isn't instant.
- **Does it need the internet?** No. Games load from the cartridge, and background networking is off.
- **Can I change the resolution?** Not yet. 640 x 360 is built into the core and helper.
- **Why does the picture sometimes look choppy on the Pi?** Rendering runs on the CPU ([0008](../adr/0008-software-rendering-headless.md)), so the Pi repeats frames when Chromium falls behind.

## Acceptance criteria
- Choosing a game from the Cartidgex playlist shows "Starting local game..." and then the game inside RetroArch.
- No browser window appears at any point.
- With the network unplugged, the game still loads and plays.
- RetroArch's menu stays responsive while the game is starting.
