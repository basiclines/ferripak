# Session lifecycle

> Historical Chromium feature, retired by [0015](../adr/0015-flat-workspace-and-platform-targets.md). See [native games](native-games.md) for current behavior.

`#play`

## Problem
Players open RetroArch's menu, reset games, switch games and quit. Each of these should behave like any other core, with nothing left running.

## Solution
Cartidgex follows RetroArch's normal controls. The menu pauses the game, **Resume** continues it, **Restart** reloads the page, and **Close Content** or quitting shuts the browser down. Each new load starts a fresh browser ([0002](../adr/0002-chromium-helper-process.md)).

## Touchpoints
- [Play a cartridge](play-cartridge.md) starts the session. [Controller input](controller-input.md) and [Game audio](game-audio.md) follow its pause rules.
- Source: `retro_run`, `retro_reset`, `retro_unload_game` and `stop` in `cartidgex/src/core.cpp`, and `Game::update` and the parent check in `cartidgex/src/host.cpp`.

## Rules
```text
Pause
├─ RetroArch stops running frames for 250 ms → the page is hidden, input and sound stop
└─ Frames resume → the page shows again, old sound is dropped
Restart
└─ Reload the game page from the cartridge; the browser keeps running
Close content or switch game
├─ Browser closes within five seconds → clean exit
├─ Still running after five seconds → the whole browser group is killed
└─ Next load → fresh browser, empty storage, no leftover state
RetroArch crashes
└─ The browser notices its parent is gone and exits
Saving
└─ No save states, rewind or in-game saves yet
```

## Parity
No known differences. Load, unload and reload were verified on the Pi 3 only.

## FAQ
- **Do games remember progress?** Not yet. Storage is wiped at every exit, and save states aren't supported.
- **Why does Restart take a moment?** The page reloads and the game boots again, but Chromium keeps running.
- **Can a closed game keep running in the background?** No. Unload ends the helper's whole process group.

## Acceptance criteria
- Opening RetroArch's menu pauses the picture and the sound, and resuming continues the same game.
- Restart returns the game to its start screen.
- Closing a game and loading another, several times in a row, works every time.
- After quitting RetroArch, no Cartidgex or Chromium process remains.
