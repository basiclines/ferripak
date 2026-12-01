# Run Chromium in a helper process beside the core

**Status:** Superseded by [0015](0015-flat-workspace-and-platform-targets.md). Historical Chromium implementation.

## Context

RetroArch loads a core as a shared library inside its own process and may load, unload and reload it many times in one session. CEF expects to own its process: it initializes once per process, runs its own message loop and launches its own subprocesses. The POC also had to exit cleanly with no orphan processes.

## Decision

Keep the core (`cartidgex_libretro.so`) free of CEF. On every game load, `retro_load_game` in `cartidgex/src/core.cpp` finds `cartidgex-host` beside the core's real path (`dladdr`) and starts it with `posix_spawn` in its own process group. The two share memory through a file descriptor passed as fd 3 ([0003](0003-shared-memory-channel.md)).

On unload, the core sets the `stop` flag and waits up to five seconds. Then it kills the whole process group. The helper also exits on its own when its parent process changes, so a crashed RetroArch doesn't leave Chromium running.

## Rejected alternatives

None recorded. **Assumption:** loading CEF inside RetroArch's process was ruled out because CEF can't be shut down and started again in the same process, which repeated load and unload need.

## Consequences

- Every load starts from a fresh browser process and a fresh private profile, so reloads are clean.
- A browser crash ends the game, not RetroArch. The core shows why on screen ([cartridge errors](../features/cartridge-errors.md)).
- Startup pays Chromium's full boot each time: about 7 to 8 seconds to first pixels on the Pi 3.
- The helper and Chromium's files must stay in the same folder as the core's real path ([0010](0010-separate-engine-and-games.md)).
- The browser group uses about 400 to 470 MiB on the Pi, on top of RetroArch.

## Parity

No known divergence.
