# Cartridge errors

> Historical Chromium feature, retired by [0015](../adr/0015-flat-workspace-and-platform-targets.md). See [native games](native-games.md) for current behavior.

`#play`

## Problem
A broken cartridge or a missing engine file shouldn't leave the player staring at a black screen or a stray window.

## Solution
The core and helper check the cartridge and engine before playing. When something fails, RetroArch shows a short reason as an on-screen message. If the helper exits, the picture turns dark red and its reason stays up for about 20 seconds.

## Touchpoints
- [Play a cartridge](play-cartridge.md) is where errors appear. [Package a game](package-game.md) catches most cartridge errors before install.
- Source: `retro_load_game` and `retro_run` in `cartidgex/src/core.cpp`, and `Cartridge::open` and `fail` in `cartidgex/src/host.cpp`.

## Rules
```text
Before the browser starts
├─ File missing → "Game not found. Select a local .cgx file."
├─ Helper missing → "Missing cartidgex-host beside the core."
└─ Other core setup failure → a short reason such as "Cannot create frame buffer."
Cartridge checks
├─ Not a zip → "Not a valid .cgx file (a zip archive is expected)."
├─ No manifest → "No manifest.json at the root of the .cgx."
├─ Manifest not JSON → "manifest.json is not a valid JSON object."
├─ No title or entry → "manifest.json needs a "title" with text." (or "entry")
├─ Unsafe entry path → "manifest.json "entry" must be a relative path such as index.html."
└─ Entry file absent → "The entry file "X" is missing from the .cgx."
Browser
├─ Chromium can't start → "Chromium could not start (code N). Check the files beside the core."
└─ Browser exits without a reason → "Browser stopped. Check Chromium resources and the core log."
After any failure
└─ Dark red picture, no sound, and the game can be closed normally
```

## Parity
No known differences.

## FAQ
- **Where do I find more detail?** The helper writes the same reason, plus lines like "Missing game asset" and "JS:" console messages, to RetroArch's log.
- **Does a missing image or script stop the game?** No. It returns 404 and is logged. The game decides what to show.
- **Will a broken cartridge crash RetroArch?** No. The failure stays in the helper process.
- **Can I catch these before installing?** Yes. `package.py` checks the manifest and entry when packing.

## Acceptance criteria
- Loading a renamed text file as `.cgx` shows "Not a valid .cgx file" and the game can be closed.
- Loading a cartridge with no manifest, a broken manifest or a missing entry shows the matching message.
- If the engine's Chromium files are missing, the player sees a message pointing at the files beside the core.
- No error leaves a browser window or a background process behind.
