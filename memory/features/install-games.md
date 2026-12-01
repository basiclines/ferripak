# Install games

> Historical Chromium feature, retired by [0015](../adr/0015-flat-workspace-and-platform-targets.md). See [current installation](../../README.md#make-and-install-a-game).

`#cartridges`

## Problem
Players want new games to show up in RetroArch without rebuilding anything or editing playlists by hand.

## Solution
Run `cartidgex/scripts/games/install.sh GAME.cgx...`. It copies the cartridges into `~/Games/cartidgex` and rebuilds RetroArch's **Cartidgex** playlist, labeled with each manifest's title ([0010](../adr/0010-separate-engine-and-games.md)). Alternatively, drop a `.cgx` into that folder and choose **Refresh Playlist** in the playlist's options.

## Touchpoints
- [Package a game](package-game.md) comes before. [Play a cartridge](play-cartridge.md) comes after. [Build and install the core](build-install-core.md) must happen first.
- Source: `cartidgex/scripts/games/install.sh` and `cartidgex/scripts/games/helpers/playlist.py`.

## Rules
```text
Install
├─ Core not installed → stops with "Run scripts/core/install.sh first."
├─ Argument isn't a .cgx file → stops before copying anything
└─ Valid cartridges → copied, playlist rebuilt from every .cgx in the folder
Update
└─ Same file name → replaces the old cartridge
Folder
├─ Default ~/Games/cartidgex
└─ CARTIDGEX_GAMES → another folder
Remove
└─ Delete the .cgx, then refresh or reinstall to update the playlist
```

## Parity
No known differences.

## FAQ
- **Do I need `sudo`?** No. Games live in your home folder.
- **Where does the playlist come from?** RetroArch's playlist folder in `retroarch.cfg`. `RETROARCH_CONFIG` points to another config.
- **Can I put cartridges in subfolders?** Yes. Refresh Playlist searches the games folder recursively.

## Acceptance criteria
- After installing a cartridge, it appears under **Playlists > Cartidgex** with its manifest title.
- A `.cgx` dropped into the games folder appears after **Refresh Playlist**.
- Installing before the core is installed explains what to do first.
- Reinstalling an updated cartridge plays the new version.
