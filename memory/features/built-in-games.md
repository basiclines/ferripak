# Built-in games

`#play`

## Problem

Players and game makers need to know which cartridges are included, how to control them and which machines have been demonstrated.

## Solution

Package and install a cartridge using [DEVELOPMENT](../../DEVELOPMENT.md#make-and-install-a-game), then pick it from **Playlists > Ferripak** in RetroArch. These are source examples, not games installed automatically with the core.

| Game | Source | Experience |
| --- | --- | --- |
| **Prism Breaker 3D** | [`games/prism-breaker`](../../games/prism-breaker/) | A 3D crystal-court brick breaker with a magnetic paddle, split-orb Prism Cores, stage palettes, synthesized collision and stage cues, and four presentation presets |
| **Slipstream** | [`games/slipstream-raylib`](../../games/slipstream-raylib/) | Anti-gravity racer with eight stacked-sprite ships, Ocean/Desert/Orbit biomes, boost pads, weapons, minimap, hangar and podium |
| **Slipstream 3D** | [`games/slipstream-3d`](../../games/slipstream-3d/) | The same race rules with Blender-modeled craft and landmarks, elevated tracks, metallic lighting, animated ocean, exhaust trails and bloom presets |
| **Snake 3D FX** | [`games/snake-fx`](../../games/snake-fx/) | 3D Snake with lighting, fog, bloom, floor reflection and particles, plus a desktop Ultra scene; the best score survives reloads |
| **Tetrad Well 3D** | [`games/tetrad-well`](../../games/tetrad-well/) | A 3D falling-shard puzzle with Arcade and Showcase cameras, synthesized event cues, four FX presets and reduced-motion controls |
| **WASM Cube** | [`games/wasm-cube-ferripak`](../../games/wasm-cube-ferripak/) | A small SDK example: a lit, spinning cube that moves and pulses |

### RetroPad controls

| Game | Controls |
| --- | --- |
| Prism Breaker 3D | D-pad or left stick moves; A launches/catches; B enables precision; X toggles Arcade and Dynamic cameras; Y toggles the predicted path guide; R3 toggles reduced motion; Select cycles Low, Medium, High and Ultra. |
| Both Slipstream games | Left/Right or left stick steers; A/Up or R2 accelerates; B/Down or L2 brakes; X/Y/R fires; Start pauses. A or Start confirms the hangar selection. |
| Slipstream | Select toggles chase/wide camera during a race. |
| Slipstream 3D | Select cycles Low, Medium and High FX. |
| Snake 3D FX | D-pad steers; A restarts; Select cycles Low, Medium, High and Ultra. |
| Tetrad Well 3D | D-pad or left stick moves; A rotates the shard; B holds; X redirects gravity; Y triggers a charged shockwave; L soft drops; R hard drops; Start pauses; L3 toggles Arcade and Showcase cameras; R3 toggles reduced motion; Select cycles Low, Medium, High and Ultra. |
| WASM Cube | D-pad moves the cube; A makes it pulse. |

The [`raylib-probe`](../../games/raylib-probe/) cartridge is a drawing diagnostic, not another full game. Retired browser/WASM-4 examples and older Snake renderers are not part of this catalogue.

## Touchpoints

- [Native game behavior](native-games.md): shared loading, audio, saves, options and errors.
- [Performance snapshot](performance.md): retained measurements, not frame-rate promises.
- [Development](../../DEVELOPMENT.md): setup, packaging, installation and keyboard launch examples.
- Source reviewed at `e40829a452b1`: `games/Cargo.toml`, each cartridge's `Cargo.toml` and `src/lib.rs`, `games/prism-breaker/{Cargo.toml,src/lib.rs,src/gameplay.rs,src/visuals.rs,src/fx_audio.rs}`, `games/tetrad-well/{Cargo.toml,src/lib.rs,src/fx_audio/*,src/visuals/*}`, `sdk/src/audio.rs`, and `games/shared/{snake,slipstream}-play/src/lib.rs` for shared controls and saves.

## Rules

```text
Choose
  Included game -> one of the six catalogue entries
  raylib Probe -> diagnostic cartridge, separate from the playable catalogue
Play
  Both Slipstream renderers -> share race rules and driving controls
  Select -> use the game-specific camera or effects action listed above
  Prism Breaker X -> switch between Arcade and Dynamic camera unless the Core Camera Mode option overrides it
  Prism Breaker R3 -> toggle camera shake and other reduced-motion movement
  Tetrad Well L3 -> switch between Arcade and Showcase camera unless the Core Camera Mode option overrides it
  Tetrad Well R3 -> stop camera shake, sweeps and event bursts without hiding the landing guide
  Tetrad Well attract play -> after GameOver, return through Title to Playing and continue placing pieces without player input
  Tetrad Well quality -> Low draws the lit well without post-processing; Medium adds quarter-resolution bloom; High adds half-resolution reflection and bloom; Ultra keeps High effects and adds showcase meshes
  Tetrad Well Showcase camera -> use restrained movement unless R3 reduced motion is enabled
  Tetrad Well post-processing failure -> use the available lower preset and identify it on the HUD
  Snake best score -> persist through RetroArch save RAM
Install
  Building the core -> does not install every game
  Cartridge packaging and installation -> follow the development guide
```

## Parity

Raspberry Pi 3 Linux ARM64 is the established target for these games, using GLES2 and bytecode or matching AOT packages. Apple Silicon remains experimental: Snake 3D FX bytecode is the demonstrated playable example, including Ultra/4K. Prism Breaker's and Tetrad Well's four-tier renderers target the GLES2 game path; their Mac behavior and full frontend parity remain unverified. See [0016](../adr/0016-macos-apple-silicon-target.md) rather than assuming that portable source proves every frontend journey.

## FAQ

- **Are the games installed with the core?** No. Package and install the cartridges separately.
- **Why are there two Slipstream games?** They share racing logic but offer the original stacked-sprite look and an upgraded modeled-3D look.
- **Does every game have Ultra graphics?** No. Snake FX, Prism Breaker and Tetrad Well expose game-specific Ultra presets; supported Core Options remain game-specific as described in [Native games](native-games.md).
- **What do Prism Breaker and Tetrad Well sound like?** Their gameplay events schedule bounded synthesized cues through the SDK's 48 kHz audio path. Neither has a recorded soundtrack.
- **Can I keep the Prism Breaker and Tetrad Well cameras still?** Yes. R3 disables shake and camera flourishes. The Core Camera Mode option takes precedence over X in Prism Breaker and L3 in Tetrad Well.

## Acceptance criteria

- A reader can find each included game's source, purpose and RetroPad controls from one catalogue.
- Installing a listed cartridge makes it available through the Ferripak playlist without installing the other examples.
- The catalogue distinguishes the raylib diagnostic from the six games and does not present retired examples as available cartridges.
- Platform notes distinguish demonstrated Pi behavior from the narrower experimental Mac proof.
- During Prism Breaker play, impacts, Prism splits, combos and stage transitions produce synthesized sound through the 48 kHz SDK path.
- In Prism Breaker, X changes the camera when Core Camera Mode is set to Game Default; a selected Core camera mode overrides X, and R3 removes camera shake and sweeps.
- Prism Breaker's Low preset keeps the arena unobstructed with smaller effect budgets; Medium adds quarter-resolution bloom over an opaque, non-reflective floor, High adds half-resolution bloom and a crisp reflected copy of the prisms, paddle, orb and court rails on a translucent floor, and Ultra adds detailed showcase models. Unavailable post-processing falls back to a lower preset and is identified on the HUD.
- During Tetrad Well play, gameplay events produce bounded, synthesized cues through the 48 kHz SDK audio path.
- In Tetrad Well, L3 switches between Arcade and Showcase when the Core Camera Mode is Game Default; a selected Core camera mode overrides L3. Arcade stays steady as gravity changes, and Showcase eases toward the active face.
- In Tetrad Well, R3 stops camera shake, stage sweeps and effect bursts while keeping the landing guide visible.
- Unattended Tetrad Well attract play resumes after GameOver → Title → Playing and continues placing pieces.
- Tetrad Well's Low preset draws the lit well without post-processing; Medium adds quarter-resolution bloom; High adds half-resolution bloom and floor reflection; Ultra keeps High effects and adds detailed showcase meshes. Showcase camera movement stays restrained and R3 can stop it. Missing post-processing falls back to a lower preset shown on the HUD.
