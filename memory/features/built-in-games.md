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
| **Prism Breaker 3D** | [`games/prism-breaker`](../../games/prism-breaker/) | A 3D crystal-court brick breaker with a magnetic paddle, split-orb Prism Cores, stage palettes, synthesized collision and stage cues, and four presentation presets |
| **Starfall Bastion 3D** | [`games/starfall-bastion`](../../games/starfall-bastion/) | A 3D trench-defense shooter prototype with a deterministic 30-second Title demo, destructible bastion, Solar/Void color shifts, four FX tiers and synthesized event cues |
| **WASM Cube** | [`games/wasm-cube-ferripak`](../../games/wasm-cube-ferripak/) | A small SDK example: a lit, spinning cube that moves and pulses |

### RetroPad controls

| Game | Controls |
| --- | --- |
| Both Slipstream games | Left/Right or left stick steers; A/Up or R2 accelerates; B/Down or L2 brakes; X/Y/R fires; Start pauses. A or Start confirms the hangar selection. |
| Slipstream | Select toggles chase/wide camera during a race. |
| Slipstream 3D | Select cycles Low, Medium and High FX. |
| Snake 3D FX | D-pad steers; A restarts; Select cycles Low, Medium, High and Ultra. |
| Prism Breaker 3D | D-pad or left stick moves; A launches/catches; B enables precision; X toggles Arcade and Dynamic cameras; Y toggles the predicted path guide; R3 toggles reduced motion; Select cycles Low, Medium, High and Ultra. |
| Starfall Bastion 3D | D-pad or left stick moves; A fires and confirms; B switches Solar/Void polarity; L selects Void; R selects Solar; Y fires a charged Mega-Beam; Start pauses, resumes or restarts; Select cycles Low, Medium, High and Ultra FX. |
| WASM Cube | D-pad moves the cube; A makes it pulse. |

The [`raylib-probe`](../../games/raylib-probe/) cartridge is a drawing diagnostic, not another full game. Retired browser/WASM-4 examples and older Snake renderers are not part of this catalogue.

## Touchpoints

- [Native game behavior](native-games.md): shared loading, audio, saves, options and errors.
- [Performance snapshot](performance.md): retained measurements, not frame-rate promises.
- [Development](../../DEVELOPMENT.md): setup, packaging, installation and keyboard launch examples.
- Source reviewed at `c28d4236e79ecbb0ea8ed74dca8230ceff391465`: `games/Cargo.toml`, cartridge manifests and entry points, `games/starfall-bastion/src/{gameplay,visuals,fx_audio}/`, `games/starfall-bastion/tests/`, `games/prism-breaker/{src/gameplay.rs,src/visuals.rs,src/fx_audio.rs}`, `sdk/src/{audio.rs,lib.rs}`, and `games/shared/{snake,slipstream}-play/src/lib.rs` for shared controls and saves.

## Rules

```text
Choose
  Included game -> one of the six catalogue entries
  raylib Probe -> diagnostic cartridge, separate from the playable catalogue
Play
  Both Slipstream renderers -> share race rules and driving controls
  Select -> use the game-specific camera or effects action listed above
  Starfall Bastion A/B/L/R/Y/Start -> fire, confirm, change polarity, fire a charged Mega-Beam, or pause/resume/restart
  Starfall Bastion Title -> loop a deterministic 30-second attract demo; A or Start begins a fresh recordable run
  Starfall Bastion reset -> return to Title and restart the attract demo
  Starfall Bastion Select -> cycle FX; an unavailable tier falls back and the HUD names the active tier
  Starfall Bastion camera -> fixed renderer view; camera-rig modes are not exposed because the renderer does not yet accept a camera pose
  Prism Breaker X -> switch between Arcade and Dynamic camera unless the Core Camera Mode option overrides it
  Prism Breaker R3 -> toggle camera shake and other reduced-motion movement
  Snake best score -> persist through RetroArch save RAM
Install
  Building the core -> does not install every game
  Cartridge packaging and installation -> follow the development guide
```

## Parity

Raspberry Pi 3 Linux ARM64 is the established target for these games, using GLES2 and bytecode or matching AOT packages. Apple Silicon remains experimental: Snake 3D FX bytecode is the demonstrated playable example, including Ultra/4K. Prism Breaker's four-tier renderer targets the GLES2 game path; its Mac behavior and full frontend parity remain unverified. Starfall Bastion uses GLSL ES 1.00 for the GLES2 path; its runtime has not been validated on either platform, and its Mac package remains experimental. See [0016](../adr/0016-macos-apple-silicon-target.md) rather than assuming that portable source proves every frontend journey.

## FAQ

- **Are the games installed with the core?** No. Package and install the cartridges separately.
- **Why are there two Slipstream games?** They share racing logic but offer the original stacked-sprite look and an upgraded modeled-3D look.
- **Does every game have Ultra graphics?** No. Snake FX, Prism Breaker and the Starfall Bastion prototype expose game-specific Ultra presets; supported Core Options remain game-specific as described in [Native games](native-games.md).
- **What does Prism Breaker sound like?** Its gameplay events schedule bounded sine and noise cues through the SDK's 48 kHz audio path. It has no recorded soundtrack.
- **Can I keep Prism Breaker's camera still?** Yes. R3 disables shake and camera flourishes. The Core Camera Mode option takes precedence over X.
- **What does Starfall Bastion sound like?** Gameplay events schedule bounded sine and noise cues through the SDK's 48 kHz audio path. It has no recorded soundtrack.

## Acceptance criteria

- A reader can find each included game's source, purpose and RetroPad controls from one catalogue.
- Installing a listed cartridge makes it available through the Ferripak playlist without installing the other examples.
- The catalogue distinguishes the raylib diagnostic from the six games and does not present retired examples as available cartridges.
- Platform notes distinguish demonstrated Pi behavior from the narrower experimental Mac proof.
- During Prism Breaker play, impacts, Prism splits, combos and stage transitions produce synthesized sound through the 48 kHz SDK path.
- During Starfall Bastion play, player shots, impacts, polarity changes, beams and clears produce synthesized sound through the 48 kHz SDK path.
- Starfall Bastion's Title runs a deterministic 30-second attract demo; A or Start begins a fresh recordable run, and reset returns to Title.
- Starfall Bastion keeps its fixed renderer view; no camera-mode control is presented until camera poses can be applied by the renderer.
- In Prism Breaker, X changes the camera when Core Camera Mode is set to Game Default; a selected Core camera mode overrides X, and R3 removes camera shake and sweeps.
- Prism Breaker's Low preset keeps the arena unobstructed with smaller effect budgets; Medium adds quarter-resolution bloom over an opaque, non-reflective floor, High adds half-resolution bloom and a crisp reflected copy of the prisms, paddle, orb and court rails on a translucent floor, and Ultra adds detailed showcase models. Unavailable post-processing falls back to a lower preset and is identified on the HUD.
- Starfall Bastion's active FX badge names the actual tier: Low draws directly, Medium adds quarter-resolution bloom and grading, High adds a mirrored bastion and half-resolution bloom, and Ultra adds detailed hulls, metallic lighting and soft contact shadows.
