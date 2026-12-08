# Built-in games

`#play`

## Problem

Players and game makers need to know which cartridges are included, how to control them and which machines have been demonstrated.

## Solution

Package and install a cartridge using [DEVELOPMENT](../../DEVELOPMENT.md#make-and-install-a-game), then pick it from **Playlists > Ferripak** in RetroArch. These are source examples, not games installed automatically with the core.

| Game | Source | Experience |
| --- | --- | --- |
| **Glimmer Circuit 3D** | [`games/glimmer-circuit`](../../games/glimmer-circuit/) | A 3D night-garden maze with moths, dew lights, hunter spirits, synthesized event cues, overhead and chase camera modes, stage palettes and four FX presets |
| **Hopper Crossing 3D** | [`games/hopper-crossing`](../../games/hopper-crossing/) | A rendered 3D freight-lane diorama with a hopping cargo pod, seeded traffic, cryogenic rivers, beacon deliveries, rewind fuel, an autoplay attract loop and synthesized event cues |
| **Prism Breaker 3D** | [`games/prism-breaker`](../../games/prism-breaker/) | A 3D crystal-court brick breaker with a magnetic paddle, split-orb Prism Cores, stage palettes, synthesized collision and stage cues, and four presentation presets |
| **Snake 3D FX** | [`games/snake-fx`](../../games/snake-fx/) | 3D Snake with lighting, fog, bloom, floor reflection and particles, plus a desktop Ultra scene; the best score survives reloads |
| **Starfall Bastion 3D** | [`games/starfall-bastion`](../../games/starfall-bastion/) | A 3D trench-defense shooter prototype with a deterministic 30-second Title demo, destructible bastion, Solar/Void color shifts, four FX tiers and synthesized event cues |
| **Slipstream** | [`games/slipstream-raylib`](../../games/slipstream-raylib/) | Anti-gravity racer with eight stacked-sprite ships, Ocean/Desert/Orbit biomes, boost pads, weapons, minimap, hangar and podium |
| **Slipstream 3D** | [`games/slipstream-3d`](../../games/slipstream-3d/) | The same race rules with Blender-modeled craft and landmarks, elevated tracks, metallic lighting, animated ocean, exhaust trails and bloom presets |
| **WASM Cube** | [`games/wasm-cube-ferripak`](../../games/wasm-cube-ferripak/) | A small SDK example: a lit, spinning cube that moves and pulses |

### RetroPad controls

| Game | Controls |
| --- | --- |
| Glimmer Circuit 3D | D-pad or left stick steers; A starts or opens a charged gate; B places a ribbon; X changes between Arcade Overhead and Dynamic Chase unless Core Camera Mode overrides it; L/R select short/long ribbons; Start pauses/resumes; Select cycles Low, Medium, High and Ultra FX. |
| Hopper Crossing 3D | D-pad or left stick hops; A starts or rewinds 120 ticks; B brakes on river carriers; X toggles Arcade and Dynamic cameras; L/R hop sideways; Start pauses/resumes; Select cycles Low, Medium, High and Ultra. |
| Prism Breaker 3D | D-pad or left stick moves; A launches/catches; B enables precision; X toggles Arcade and Dynamic cameras; Y toggles the predicted path guide; R3 toggles reduced motion; Select cycles Low, Medium, High and Ultra. |
| Snake 3D FX | D-pad steers; A restarts; Select cycles Low, Medium, High and Ultra. |
| Starfall Bastion 3D | D-pad or left stick moves; A fires and confirms; B switches Solar/Void polarity; L selects Void; R selects Solar; Y fires a charged Mega-Beam; Start pauses, resumes or restarts; Select cycles Low, Medium, High and Ultra FX. |
| Both Slipstream games | Left/Right or left stick steers; A/Up or R2 accelerates; B/Down or L2 brakes; X/Y/R fires; Start pauses. A or Start confirms the hangar selection. |
| Slipstream | Select toggles chase/wide camera during a race. |
| Slipstream 3D | Select cycles Low, Medium and High FX. |
| WASM Cube | D-pad moves the cube; A makes it pulse. |

The [`raylib-probe`](../../games/raylib-probe/) cartridge is a drawing diagnostic, not another full game. Retired browser/WASM-4 examples and older Snake renderers are not part of this catalogue.

## Touchpoints

- [Native game behavior](native-games.md): shared loading, audio, saves, options and errors.
- [Performance snapshot](performance.md): retained measurements, not frame-rate promises.
- [Development](../../DEVELOPMENT.md): setup, packaging, installation and keyboard launch examples.
- Source reviewed at `ca9beb253e1c`: `games/Cargo.toml`, each cartridge's `Cargo.toml` and `src/lib.rs`, `games/prism-breaker/{Cargo.toml,src/lib.rs,src/gameplay.rs,src/visuals.rs,src/fx_audio.rs}`, `sdk/src/audio.rs`, and `games/shared/{snake,slipstream}-play/src/lib.rs` for shared controls and saves.
- Source reviewed at `c28d4236e79ecbb0ea8ed74dca8230ceff391465`: `games/Cargo.toml`, cartridge manifests and entry points, `games/starfall-bastion/src/{gameplay,visuals,fx_audio}/`, `games/starfall-bastion/tests/`, `games/prism-breaker/{src/gameplay.rs,src/visuals.rs,src/fx_audio.rs}`, `sdk/src/{audio.rs,lib.rs}`, and `games/shared/{snake,slipstream}-play/src/lib.rs` for shared controls and saves.
- Glimmer Circuit visuals reviewed at `58a60ccf4dcde0b455ec1220194ea8e11bc30abc`: `games/glimmer-circuit/src/visuals/{scene.rs,lighting.rs,meshes.rs,meshes/world.rs,shaders.rs,postfx.rs,hud.rs,effects.rs,palette.rs}` and `games/glimmer-circuit/tests/quality_sync.rs` for the read-only garden scene, tier-dependent point lights, FX tiers and HUD.
- Glimmer Circuit sound and camera reviewed at `080614d1dbaa8d4e73a5012227b29b1546ec3eb5`: `games/glimmer-circuit/src/fx_audio/{mod.rs,synth.rs,camera.rs}`, `src/{lib.rs,cartridge_input.rs}`, and `tests/audio_camera.rs` for event cues, camera overrides and presentation state.
- Hopper Crossing presentation reviewed at `7fa27112f3a3`: `games/hopper-crossing/src/visuals/scene.rs::{build_frame,ultra_camera_offset}`, `games/hopper-crossing/src/visuals/renderer.rs::Renderer::{draw,capabilities}`, `games/hopper-crossing/src/visuals/renderer/{lighting.rs::LightingProgram::{set_frame,set_object_emission},render_scene.rs::camera,water.rs::WaterProgram::draw_reflection,soft_shadows.rs}`, and `games/hopper-crossing/src/visuals/postfx.rs::plan_with_capabilities` for scene composition, object-scoped emission, rendering, and quality fallback.
- Hopper Crossing sound calculations reviewed at `ce5572bde9df59b38293f5947a465b3d619ccafd`: `games/hopper-crossing/src/fx_audio/synth.rs`, `src/lib.rs`, and `tests/audio_camera.rs`.
- Hopper Crossing camera and input wiring reviewed at `55c5e0b49789a636bb4b2e4215f9e62caeaa3bf3`: `games/hopper-crossing/src/{input.rs,lib.rs}`, `src/fx_audio/camera.rs`, `src/visuals/{scene.rs,renderer.rs,renderer/render_scene.rs}`, and `tests/{audio_camera.rs,input_bridge.rs}`. The shell translates the rig into a visuals-owned presentation contract; the mode comes from the saved gameplay snapshot unless a Core Camera Mode option overrides it.

## Rules

```text
Choose
  Playable catalogue entry -> one of eight entries: seven full games or the WASM Cube SDK example
  raylib Probe -> diagnostic cartridge, separate from the playable catalogue
Play
  Both Slipstream renderers -> share race rules and driving controls
  Select -> use the game-specific camera or effects action listed above
  Starfall Bastion A/B/L/R/Y/Start -> fire, confirm, change polarity, fire a charged Mega-Beam, or pause/resume/restart
  Starfall Bastion Title -> loop a deterministic 30-second attract demo; A or Start begins a fresh recordable run
  Starfall Bastion reset -> return to Title and restart the attract demo
  Starfall Bastion Select -> cycle FX; an unavailable tier falls back and the HUD names the active tier
  Starfall Bastion camera -> fixed renderer view; camera-rig modes are not exposed because the renderer does not yet accept a camera pose
  Glimmer Circuit -> collect dew lights, place ribbons to lure hunters, charge the gate, and move through seeded garden mazes
  Glimmer Circuit X -> switch between Arcade Overhead and Dynamic Chase
  Glimmer Circuit Core Camera Mode -> Chase selects Dynamic Chase; Wide selects Arcade Overhead and takes precedence over X
  Glimmer Circuit audio -> gameplay events schedule bounded procedural cues through the SDK's 48 kHz audio path
  Glimmer Circuit L/R -> select the one-charge short ribbon or two-charge long ribbon
  Glimmer Circuit Start -> start, pause or resume according to game state
  Glimmer Circuit Select -> cycle FX; an unavailable tier falls back and the HUD names the active tier
  Glimmer Circuit FX -> Low draws directly with lighting and fog; Medium adds two tier-dependent point lights, quarter-resolution bloom and grading; High adds four point lights, half-resolution bloom and a floor reflection; Ultra keeps four point lights and adds metallic lighting, garden details and contact shadows
  Hopper Crossing -> complete three beacon deliveries to clear a stage; safely land on a river carrier, collect sparks to refill rewind fuel, and use the seeded attract driver to preview play
  Hopper Crossing audio -> gameplay events schedule bounded synthesized cues through the SDK audio path
  Hopper Crossing X -> switch between Arcade Overhead and Dynamic Chase; a selected Core Camera Mode option takes precedence
  Hopper Crossing camera motion -> Dynamic Chase eases and banks during hops, widens at docks and surges, and sweeps at stage clear; Attract and Paused stay still
  Hopper Crossing FX -> Low draws directly with lighting and fog; Medium adds quarter-resolution bloom and grading; High adds half-resolution bloom, moving highlights and river reflections; Ultra adds metallic lighting, extra model detail and contact shadows
  Prism Breaker X -> switch between Arcade and Dynamic camera unless the Core Camera Mode option overrides it
  Prism Breaker R3 -> toggle camera shake and other reduced-motion movement
  Snake best score -> persist through RetroArch save RAM
Install
  Building the core -> does not install every game
  Cartridge packaging and installation -> follow the development guide
```

## Parity

Raspberry Pi 3 Linux ARM64 is the established target for these games, using GLES2 and bytecode or matching AOT packages. Apple Silicon remains experimental: Snake 3D FX bytecode is the demonstrated playable example, including Ultra/4K. Prism Breaker's four-tier renderer targets the GLES2 game path; its Mac behavior and full frontend parity remain unverified. Starfall Bastion and Glimmer Circuit use GLSL ES 1.00 for the GLES2 path; their runtime has not been validated on either platform, and their Mac packages remain experimental. Hopper Crossing's macOS bytecode package path builds, but that does not verify RetroArch startup, graphics, audio or full frontend parity. See [0016](../adr/0016-macos-apple-silicon-target.md) rather than assuming that portable source proves every frontend journey.

## FAQ

- **Are the games installed with the core?** No. Package and install the cartridges separately.
- **Why are there two Slipstream games?** They share racing logic but offer the original stacked-sprite look and an upgraded modeled-3D look.
- **Does every game have Ultra graphics?** No. Snake FX, Prism Breaker, Starfall Bastion, Glimmer Circuit and Hopper Crossing expose game-specific Ultra presets; supported Core Options remain game-specific as described in [Native games](native-games.md).
- **What do Glimmer Circuit, Prism Breaker, Starfall Bastion and Hopper Crossing sound like?** Their gameplay events schedule synthesized cues through the SDK's 48 kHz audio path. None uses a recorded soundtrack.
- **Can I change game cameras?** Glimmer Circuit and Hopper Crossing use X to switch Arcade Overhead and Dynamic Chase unless Core Camera Mode selects a mode. Prism Breaker's R3 disables shake and camera flourishes, and Core Camera Mode takes precedence over X.

## Acceptance criteria

- Readers can find every listed game's source, purpose and RetroPad controls from one catalogue.
- Installing a listed cartridge makes it available through the Ferripak playlist without installing the other examples.
- The catalogue distinguishes eight playable entries (seven full games plus the WASM Cube SDK example) from the raylib diagnostic and does not present retired examples as available cartridges.
- Platform notes distinguish demonstrated Pi behavior from the narrower experimental Mac proof.
- During Prism Breaker play, impacts, Prism splits, combos and stage transitions produce synthesized sound through the 48 kHz SDK path.
- During Starfall Bastion play, player shots, impacts, polarity changes, beams and clears produce synthesized sound through the 48 kHz SDK path.
- Starfall Bastion's Title runs a deterministic 30-second attract demo; A or Start begins a fresh recordable run, and reset returns to Title.
- Starfall Bastion keeps its fixed renderer view; no camera-mode control is presented until camera poses can be applied by the renderer.
- In Prism Breaker, X changes the camera when Core Camera Mode is set to Game Default; a selected Core camera mode overrides X, and R3 removes camera shake and sweeps.
- Prism Breaker's Low preset keeps the arena unobstructed with smaller effect budgets; Medium adds quarter-resolution bloom over an opaque, non-reflective floor, High adds half-resolution bloom and a crisp reflected copy of the prisms, paddle, orb and court rails on a translucent floor, and Ultra adds detailed showcase models. Unavailable post-processing falls back to a lower preset and is identified on the HUD.
- Hopper Crossing draws its immutable scene frame in the WASM game loop. Its four FX tiers use direct Low rendering, quarter-resolution Medium bloom, High river reflections with half-resolution bloom, and an Ultra metallic showcase with detailed models and soft contact shadows; failed shader or target checks lower the active tier and report requested and active tiers on the HUD.
- During Hopper Crossing play, hops, near misses, sparks, collisions, deliveries and stage hazards produce short synthesized cues. The SDK sends 48 kHz stereo audio after each game update.
- During Hopper Crossing play, X changes the rendered camera between Arcade Overhead and Dynamic Chase when Core Camera Mode is set to Game Default. Dynamic Chase eases and banks during hops, widens around docks and surges, and remains still in Attract and Paused. Camera tracking is independent of the FX tier, while Ultra adjusts the camera's base framing.
- During Glimmer Circuit play, dew, combos, ribbon placement, gate charge, near misses, hits, Warden events, pauses and clears schedule bounded synthesized cues through the SDK audio path. X changes the camera between Arcade Overhead and Dynamic Chase unless Core Camera Mode overrides it. Dynamic Chase smoothly tracks within a bounded offset, stops in Title, Attract and Paused, and sweeps during StageClear.
- Starfall Bastion's active FX badge names the actual tier: Low draws directly, Medium adds quarter-resolution bloom and grading, High adds a mirrored bastion and half-resolution bloom, and Ultra adds detailed hulls, metallic lighting and soft contact shadows.
- Glimmer Circuit's active FX badge names the actual tier and its lighting is visibly tier-dependent: Low has no point lights, Medium has two, and High and Ultra have four; Medium adds quarter-resolution bloom and grading, High adds a garden-floor reflection and half-resolution bloom, and Ultra adds detailed props, metallic lighting and soft contact shadows.
