# Built-in games

`#play`

## Problem

Players and game makers need to know which cartridges are included, how to control them and which machines have been demonstrated.

## Solution

Package and install a cartridge using [DEVELOPMENT](../../DEVELOPMENT.md#make-and-install-a-game), then pick it from **Playlists > Ferripak** in RetroArch. These are source examples, not games installed automatically with the core.

| Game | Source | Experience |
| --- | --- | --- |
| **Slipstream** | [`games/slipstream-raylib`](../../games/slipstream-raylib/) | Anti-gravity racer with eight stacked-sprite ships, Ocean/Desert/Orbit biomes, boost pads, weapons, minimap, hangar and podium |
| **Slipstream 3D** | [`games/slipstream-3d`](../../games/slipstream-3d/) | The same race rules with Blender-modeled craft and landmarks, elevated tracks, metallic lighting, animated ocean, exhaust trails and bloom presets |
| **Snake 3D FX** | [`games/snake-fx`](../../games/snake-fx/) | 3D Snake with lighting, fog, bloom, floor reflection and particles, plus a desktop Ultra scene; the best score survives reloads |
| **Prism Breaker 3D** | [`games/prism-breaker`](../../games/prism-breaker/) | A 3D crystal-court brick breaker with a magnetic paddle, split-orb Prism Cores, stage palettes and Low-to-Ultra presentation presets |
| **WASM Cube** | [`games/wasm-cube-ferripak`](../../games/wasm-cube-ferripak/) | A small SDK example: a lit, spinning cube that moves and pulses |

### RetroPad controls

| Game | Controls |
| --- | --- |
| Both Slipstream games | Left/Right or left stick steers; A/Up or R2 accelerates; B/Down or L2 brakes; X/Y/R fires; Start pauses. A or Start confirms the hangar selection. |
| Slipstream | Select toggles chase/wide camera during a race. |
| Slipstream 3D | Select cycles Low, Medium and High FX. |
| Snake 3D FX | D-pad steers; A restarts; Select cycles Low, Medium, High and Ultra. |
| Prism Breaker 3D | D-pad or left stick moves; A launches/catches; B enables precision; X toggles camera; Y toggles path guide; Select cycles Low, Medium, High and Ultra. |
| WASM Cube | D-pad moves the cube; A makes it pulse. |

The [`raylib-probe`](../../games/raylib-probe/) cartridge is a drawing diagnostic, not another full game. Retired browser/WASM-4 examples and older Snake renderers are not part of this catalogue.

## Touchpoints

- [Native game behavior](native-games.md): shared loading, audio, saves, options and errors.
- [Performance snapshot](performance.md): retained measurements, not frame-rate promises.
- [Development](../../DEVELOPMENT.md): setup, packaging, installation and keyboard launch examples.
- Source reviewed at `fa4ee25`: `games/Cargo.toml`, each cartridge's `Cargo.toml` and `src/lib.rs`, `games/prism-breaker/{Cargo.toml,src/lib.rs,src/gameplay.rs,src/visuals.rs}`, and `games/shared/{snake,slipstream}-play/src/lib.rs` for shared controls and saves.

## Rules

```text
Choose
  Included game -> one of the five catalogue entries
  raylib Probe -> diagnostic cartridge, separate from the playable catalogue
Play
  Both Slipstream renderers -> share race rules and driving controls
  Select -> use the game-specific camera or effects action listed above
  Snake best score -> persist through RetroArch save RAM
Install
  Building the core -> does not install every game
  Cartridge packaging and installation -> follow the development guide
```

## Parity

Raspberry Pi 3 Linux ARM64 is the established target for these games, using GLES2 and bytecode or matching AOT packages. Apple Silicon remains experimental: Snake 3D FX bytecode is the demonstrated playable example, including Ultra/4K. Prism Breaker's four-tier renderer targets the GLES2 game path; its Mac behavior and full frontend parity remain unverified. See [0016](../adr/0016-macos-apple-silicon-target.md) rather than assuming that portable source proves every frontend journey.

## FAQ

- **Are the games installed with the core?** No. Package and install the cartridges separately.
- **Why are there two Slipstream games?** They share racing logic but offer the original stacked-sprite look and an upgraded modeled-3D look.
- **Does every game have Ultra graphics?** No. Snake FX and Prism Breaker expose game-specific Ultra presets; supported Core Options remain game-specific as described in [Native games](native-games.md).

## Acceptance criteria

- A reader can find each included game's source, purpose and RetroPad controls from one catalogue.
- Installing a listed cartridge makes it available through the Ferripak playlist without installing the other examples.
- The catalogue distinguishes the raylib diagnostic from the five games and does not present retired examples as available cartridges.
- Platform notes distinguish demonstrated Pi behavior from the narrower experimental Mac proof.
