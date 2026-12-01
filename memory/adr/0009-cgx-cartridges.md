# Package games as `.cgx` cartridges read in place

**Status:** Superseded by [0015](0015-flat-workspace-and-platform-targets.md). Historical Chromium implementation.

## Context

The first POC loaded a loose HTML entry file and found its assets in sibling folders. Games have many files, and installing or removing one should be as easy as copying a single file. RetroArch also extracts zip content by default, which would scatter files on disk.

## Decision

A game is a `.cgx`: a zip with `manifest.json` at its root (`title` and `entry` required) and any layout beside it. The core advertises the `cgx` extension with `need_fullpath` and `block_extract`, so RetroArch passes the file path untouched.

The helper's `Cartridge` class in `cartidgex/src/host.cpp` reads entries straight from the zip with miniz, by exact case-sensitive name, and validates the manifest before Chromium starts. Nothing is extracted. `cartidgex/scripts/games/package.py` writes deterministic zips (sorted entries, fixed timestamps, no dot-files), and `--route DIR` ships only the manifest and one folder.

## Rejected alternatives

- Loose entry file with sibling assets: the original POC. Installing meant copying folders, and a game had no single identity or manifest.

## Consequences

- One file per game. Copy it in to install, delete it to remove.
- No temporary files and no zip-slip risk.
- The same source always packs to the same bytes.
- Any edit means repacking. A game can't write into its cartridge, so future saves must live outside it.
- `package.py` and the helper both validate `entry`, and must stay in sync.

## Parity

No known divergence.
