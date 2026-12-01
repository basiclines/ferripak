# Build and install the core

> Historical Chromium feature, retired by [0015](../adr/0015-flat-workspace-and-platform-targets.md). See [the current Pi build](../../README.md#build-and-install-raspberry-pi).

`#setup`

## Problem
Players need the Cartidgex engine in RetroArch once, built for their machine, before any game can run.

## Solution
On the target machine, run `cartidgex/scripts/core/build.sh`, then `cartidgex/scripts/core/install.sh`. The build downloads the pinned Chromium runtime on first use ([0001](../adr/0001-pinned-prebuilt-cef.md)) and writes the core, helper and Chromium files to `cartidgex/dist/`. The install copies them to `/usr/local/lib/cartidgex` and adds the core to RetroArch's core list as **Cartidgex (Web games)** ([0010](../adr/0010-separate-engine-and-games.md)).

## Touchpoints
- [Install games](install-games.md) follows. [Headless checks](headless-checks.md) verify the build. The README lists the system packages.
- Source: `cartidgex/scripts/core/build.sh`, `cartidgex/scripts/core/install.sh`, `cartidgex/scripts/core/helpers/fetch-cef.sh`, `cartidgex/scripts/core/helpers/retroarch-paths.sh`, `cartidgex/CMakeLists.txt` and `cartidgex/cartidgex_libretro.info`.

## Rules
```text
Build
├─ First run → downloads and checks the pinned CEF, then builds
├─ Unsupported CPU → stops with "Unsupported CEF architecture"
└─ DIST argument → builds into another folder
Install
├─ Folders from retroarch.cfg → core linked, .info installed
├─ sudo → only for folders the user can't write
└─ CARTIDGEX_PREFIX → another engine folder
Running
├─ RetroArch as root → games refuse to start
└─ Replacing the engine → close RetroArch first
```

## Parity
- **Raspberry Pi 3:** build with `JOBS=2` to limit parallel compiles. The first build compiles CEF's wrapper library, which takes a while. Never copy an x86-64 build to the Pi.
- **x86-64 desktop:** the default parallel build works. No recorded install run yet.

## FAQ
- **Why does the first build need the internet?** To download CEF once. Games never need it.
- **How big is the install?** Mostly Chromium. The install strips debug symbols from `libcef.so` to save space.
- **Do I rebuild for new games?** No. Games install separately.
- **Which Linux?** Debian 13 on x86-64 or ARM64, with Chromium's namespace sandbox and a regular user.

## Acceptance criteria
- After build and install, **Cartidgex (Web games)** appears in RetroArch's core list.
- Loading a sample cartridge with the installed core plays it.
- Rebuilding and reinstalling replaces the engine without touching installed games.
- On a Pi, the build completes with `JOBS=2`.
