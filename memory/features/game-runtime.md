# Game runtime

> Historical Chromium feature, retired by [0015](../adr/0015-flat-workspace-and-platform-targets.md). See [native games](native-games.md) for current behavior.

`#cartridges`

## Problem
Game makers need to know what their web game can rely on inside a cartridge, so it works offline in RetroArch without changes at play time.

## Solution
A cartridge's page runs in a sandboxed Chromium at `https://game.invalid/`, served straight from the `.cgx` ([0004](../adr/0004-private-game-origin.md)). It behaves like a normal https site with no network: ES modules, `fetch()`, WebGL 2, WebAssembly and Web Audio work. The page is 640 x 360 and receives the controller as keyboard keys.

## Touchpoints
- [Package a game](package-game.md) builds the cartridge. [Controller input](controller-input.md) and [Game audio](game-audio.md) describe what players feel.
- Source: `GameScheme` and `Game` in `cartidgex/src/host.cpp`. The two samples, `games/cube-circuit` (Three.js) and `games/wasm-cube` (WebAssembly).

## Rules
```text
Assets
├─ Relative URLs → served from the cartridge with the right MIME type
├─ .wasm loaded from a script → fetch(new URL('../x.wasm', import.meta.url))
├─ Missing file → 404, logged as "Missing game asset"
└─ Any external URL, CDN or API → blocked
Navigation
└─ Links or popups away from the origin → blocked
Input
├─ D-pad → ArrowLeft, ArrowRight, ArrowUp, ArrowDown keydown and keyup
└─ A → one Space tap per press, never repeats
Audio
└─ Create the AudioContext inside the first key handler
Storage
└─ Fresh private profile per launch → localStorage and IndexedDB start empty
```

## Parity
- Rendering always uses SwiftShader on the CPU ([0008](../adr/0008-software-rendering-headless.md)).
- **Raspberry Pi 3:** WebGL is the slowest step. From key to responding paint, the Three.js sample took a median 58 ms, against 24 ms for WASM.
- **x86-64 desktop:** not measured yet.

## FAQ
- **Can I use a framework or bundler?** Yes, as long as the output is static files with relative URLs.
- **Can I load fonts or scripts from a CDN?** No. Bundle everything into the cartridge.
- **Can I use inline scripts?** No. The Content-Security-Policy allows scripts from the cartridge only. Inline styles are allowed.
- **How do I test outside RetroArch?** Run `cartidgex-host` with the cartridge and an output `.ppm` path to capture a frame, or use the [headless checks](headless-checks.md).
- **Can the game save progress?** Not yet. Storage is wiped at exit.

## Acceptance criteria
- A game that uses ES modules, a WebAssembly file and relative assets loads from its cartridge with no network.
- Arrow keys and Space in the game respond to the D-pad and A.
- A game that creates its `AudioContext` on the first key press plays sound through RetroArch.
- A request to an external URL fails without breaking the rest of the game.
