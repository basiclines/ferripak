# Install the engine once and games separately

**Status:** Superseded by [0015](0015-flat-workspace-and-platform-targets.md) for the Chromium implementation. Installing the engine and games separately remains part of Rustro.

## Context

The engine bundle (core, helper and Chromium runtime) is large and changes rarely. Games change often. The core finds its helper beside its own real path ([0002](0002-chromium-helper-process.md)), and RetroArch expects every core in one configured folder.

## Decision

- **Engine:** `cartidgex/scripts/core/install.sh` copies the bundle to `/usr/local/lib/cartidgex` (`CARTIDGEX_PREFIX` changes it), strips `libcef.so`, symlinks `cartidgex_libretro.so` into RetroArch's core folder and installs the `.info` file. Folders come from `retroarch.cfg`. It uses `sudo` only where the user can't write.
- **Games:** `cartidgex/scripts/games/install.sh` copies `.cgx` files into `~/Games/cartidgex` (`CARTIDGEX_GAMES` changes it) and rewrites RetroArch's `Cartidgex.lpl` playlist. The playlist keeps scan settings, so RetroArch's Refresh Playlist also finds dropped-in cartridges.

## Rejected alternatives

None found.

## Consequences

- Adding or updating a game needs no rebuild or `sudo`.
- The symlink lets the core find its helper while RetroArch sees it in its normal core folder.
- Close RetroArch before replacing the engine.
- Games install only after the core does, because the playlist points to the installed core.

## Parity

No known divergence.
