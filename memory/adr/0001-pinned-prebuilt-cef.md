# Build against a pinned prebuilt CEF

**Status:** Superseded by [0015](0015-flat-workspace-and-platform-targets.md). Historical Chromium implementation.

## Context

The core needs a full Chromium to run WebGL, ES modules and WebAssembly. Building Chromium from source takes hours on a fast machine and isn't practical on a Raspberry Pi 3 with about 905 MiB of RAM.

## Decision

Use the CEF (Chromium Embedded Framework) minimal distribution from [Spotify's CEF builds](https://cef-builds.spotifycdn.com/index.html), pinned to CEF 158.0.6 (Chromium 158.0.8127.89). `cartidgex/scripts/core/helpers/fetch-cef.sh` picks the archive for the machine's CPU, checks its SHA-1 and extracts it to `cartidgex/.build/cef`. `cartidgex/scripts/core/build.sh` runs it on first use. The core and helper are built on the target architecture.

## Rejected alternatives

- Building Chromium or CEF from source: too slow and too large for this POC, and impossible on the Pi itself.

## Consequences

- Builds are reproducible: the same archive and checksum every time.
- The first build needs the network once to download CEF.
- Upgrading Chromium means changing the archive name and checksum for each architecture, then rebuilding and retesting both.
- The bundle ships Chromium's libraries and resources beside the core ([0010](0010-separate-engine-and-games.md)). The install strips debug symbols from `libcef.so`.
- Security fixes arrive only when the pin is updated.

## Parity

- **Archive:** each CPU has its own archive and SHA-1 in `fetch-cef.sh`. Any other CPU stops with "Unsupported CEF architecture".
- **Build time:** the Pi needs `JOBS=2` to fit in memory, and its first build of CEF's wrapper library is slow.
