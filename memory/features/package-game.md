# Package a game

> Historical Chromium feature, retired by [0015](../adr/0015-flat-workspace-and-platform-targets.md). See [current packaging](../../DEVELOPMENT.md#make-and-install-a-game).

`#cartridges`

## Problem
A web game is a folder of many files. Game makers need one file to share and install, and they want to keep source files out of it.

## Solution
Put `manifest.json` at the game folder's root, with a `title` and an `entry` HTML path. Run `cartidgex/scripts/games/package.py FOLDER`. It checks the manifest and writes `FOLDER.cgx` beside the folder ([0009](../adr/0009-cgx-cartridges.md)). Add `--route DIR` to ship only the manifest and that subfolder, or pass an output path to write elsewhere.

## Touchpoints
- [Install games](install-games.md) is the next step. [Game runtime](game-runtime.md) covers what the packed game can do. [Cartridge errors](cartridge-errors.md) lists the checks the player sees.
- Source: `cartidgex/scripts/games/package.py`, and `Cartridge::open` in `cartidgex/src/host.cpp`.

## Rules
```text
Manifest
├─ title and entry → required non-empty text
├─ id, version, author, description → optional, non-empty text when present
├─ entry → relative path of letters, digits, . _ - and /, no ".."
└─ entry file missing → packing stops with a clear error
Contents
├─ Default → the whole folder
├─ --route DIR → manifest.json plus DIR only, and the entry must be inside DIR
└─ Dot-files → never packed
Output
└─ Same source → byte-identical .cgx (sorted entries, fixed timestamps)
```

## Parity
No known differences. Cartridges contain no machine code, so the same `.cgx` runs on both targets.

## FAQ
- **Can I pack on my laptop and play on the Pi?** Yes. Copy the single `.cgx` and install it there. Don't unpack it.
- **Why use `--route`?** To keep sources, `package.json` or build tools in the game folder without shipping them. WASM Cube uses `--route app`.
- **Does packing build my game?** No. Run the game's own build first, for example `npm run build` for WASM Cube.
- **Can I rename the `.cgx`?** Yes. The playlist shows the manifest's title, not the file name.

## Acceptance criteria
- Packing a folder with a valid manifest writes one `.cgx` that loads in RetroArch.
- Packing with `--route app` produces a cartridge containing only `manifest.json` and `app/`.
- Packing a folder whose entry is missing stops with an error and writes no cartridge.
- Packing the same folder twice gives identical files.
