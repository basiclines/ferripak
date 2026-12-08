# Hopper Crossing 3D Architecture

This guide describes the implemented modular Hopper Crossing 3D cartridge.
Gameplay owns deterministic simulation, progression, attract play, rewind, and
save data; visuals and sound/FX consume gameplay snapshots and events through
the boundaries below.

## Ownership

| Domain | Owned paths | Responsibility |
| --- | --- | --- |
| Gameplay | `src/gameplay/*`, `tests/gameplay_*.rs`, `tests/bot_*.rs`, `tests/save_*.rs` | Deterministic state, entities, fixed-tick rules, stages, attract intents, and save data; `stages::StageView` projects shared lane rules read-only from state or snapshot |
| Visual Artist | `src/visuals/*` | Read-only presentation of `&GameSnapshot`; `scene.rs` composes frames, `traffic.rs` builds lane and moving-object frames through `stages::StageView`, and `environment.rs` defines palettes, scenery, and lighting; the WASM-only renderer draws the scene and HUD |
| Sound and FX | `src/fx_audio/*`, `tests/audio_*.rs` | Pure gameplay-event-to-cue mapping and camera presentation; feature-copy entry in `memory/features/built-in-games.md` |
| Cartridge shell | `src/lib.rs` | SDK lifecycle, input bridge, and dispatch to the domain modules |

Gameplay has no dependency on raylib, visuals, FX, or the cartridge shell.
Visuals only read gameplay snapshots and never mutate simulation state. Sound
and FX consume events and snapshots without changing gameplay. The shell is
the sole integration point; raylib, SDK host calls, and window initialization
are compiled only for `wasm32`.

## Dependency graph and public boundaries

```text
cartridge shell --> input ------> gameplay
       |                         |
       |                         +--> snapshot/events --> visuals
       |                         +--> snapshot/events --> fx_audio
       +--> visuals-owned camera presentation
```

Arrows point from a consumer to the module it depends on. `gameplay` is pure
simulation and defines the stable domain boundary. The cartridge shell is the
only module that coordinates these domain boundaries. Visuals and FX consume
read-only snapshots/events; the shell translates the FX camera result into
`visuals::CameraPresentation` before calling the renderer.

- `InputFrame { hop: Option<Direction>, brake: bool, pause: bool }` is the
  shell-to-gameplay input.
- `rules::step(&mut GameState, InputFrame) -> Vec<GameEvent>` advances one
  simulation step and returns immutable event values.
- `rules::step_with_camera_toggle(&mut GameState, InputFrame, bool) ->
  Vec<GameEvent>` also applies camera-mode changes; its boolean is a
  rising-edge input, not a held-button state.
- `GameState::snapshot(&self) -> GameSnapshot` exposes a copy-only view for
  presentation and automation; `GameSnapshot::session` groups the game mode
  and `CameraMode` in a `SessionSnapshot`, and presentation code never receives
  mutable state.

The host-independent `input` module owns normalization and input edge state:
`InputBridge::sample(RetroPadState) -> CartridgeInput` maps a button mask and
normalized left-stick pair to an `InputFrame`, plus SELECT and X rising edges.
`InputBridge::record_hop(Direction)` updates the diagonal tie-break axis only
after gameplay reports a successful hop. On WASM, the shell supplies
`ferripak::buttons(0)` and `ferripak::stick_left(0)`, synchronizes the active
`QualityTier` from `ferripak::quality()` when the option changes, and cycles
the tier on a SELECT rising edge. A missing quality override selects High.

`visuals::scene::build_frame(&GameSnapshot, QualityTier) -> SceneFrame` is the
read-only presentation boundary. `visuals::hud::build(&GameSnapshot) ->
HudFrame` and `visuals::postfx::plan(QualityTier, bool) -> EffectPlan` derive
display plans without gameplay writes. `visuals::CameraPresentation` carries
camera offset, bank and wide framing without depending on the FX domain. On
WASM, `visuals::Renderer::draw` consumes the scene and camera presentation,
compiles the GLES2 programs, draws the 3D world and HUD, and applies available
post-processing; native tests exercise the pure frame and fallback plans
without creating GPU resources. `fx_audio::synth::cues(&[GameEvent]) ->
CueBatch` provides deterministic event-to-cue mapping; `FxAudio::schedule` adds
bounded voice, cooldown, and stinger state, and `FxAudio::update` plays its
cues through `ferripak::audio` on WASM. `CameraRig::update(Option<CameraMode>, &GameSnapshot) -> CameraFrame` computes
camera presentation from the saved gameplay camera mode, an optional Core
Camera Mode override, and the snapshot. The shell sends the X-button rising
edge through `rules::step_with_camera_toggle`, translates the rig frame into
the visuals-owned contract, and passes that contract to the renderer. A Core
override takes precedence without changing saved gameplay state.

## Module map

- `gameplay/state.rs` owns modes, transitions, and immutable snapshots;
  `GameSnapshot::session` groups the game and camera modes in
  `SessionSnapshot`; `GameState` groups stage/run progress, world motion, and
  rewind history, while history records group courier, run, and world data.
  Courier history includes buffered input and lethal-grace ticks so rewind
  restores the complete simulation snapshot.
- `gameplay/state.rs` owns the shared fixed simulation tick-rate constant.
- `gameplay/entities.rs` owns grid coordinates and simulation entities.
- `gameplay/rules.rs` owns fixed-step dispatch and mode transitions; `gameplay/rules/active.rs`, `progression.rs`, and `history.rs` separate tick phases, progression, and rewind history.
- `gameplay/physics.rs` owns swept fixed-point collisions, carrier support/riding, and pickups.
- `gameplay/stages.rs` owns lane profiles and deterministic wave scaling.
- `gameplay/stages.rs` owns named tide-cycle, telegraph, submerge, and surge durations consumed by both gameplay and presentation.
- `gameplay/stages::StageView` exposes the same deterministic traffic, carrier,
  tide, and surge calculations to visuals from immutable state or snapshot data.
- `gameplay/bot.rs` emits ordinary input intents for attract play.
- `gameplay/save.rs` owns the versioned persistent-data envelope and current-state validation; `gameplay/save_history.rs` encodes and validates fixed-width rewind records.
- `input.rs` owns host-independent button edges, stick deadzone/thresholds,
  direction selection, and successful-hop axis history.
- `visuals/scene.rs` composes a read-only scene frame and defines the camera
  presentation contract consumed by the renderer.
- `visuals/traffic.rs` owns lane frames and deterministic moving-object presentation.
- `visuals/environment.rs` owns stage palettes, scenery, and lighting definitions.
- `visuals/meshes.rs` describes shared and tier-specific geometry.
- `visuals/shaders.rs` contains GLES2-compatible shader sources.
- `visuals/postfx.rs` selects effects and explicit lower-tier fallback.
- `visuals/hud.rs` derives presentation data from a snapshot.
- `visuals/renderer.rs` owns WASM resource lifecycle and dispatches drawing; `renderer/lighting.rs` checks and updates lighting programs, `renderer/water.rs` owns the checked river-reflection pass and water shader, `renderer/soft_shadows.rs` draws shader-feathered Ultra contact shadows, `renderer/render_targets.rs` checks, lazily allocates and releases post-processing targets, `renderer/render_scene.rs` draws the world frame using the visuals-owned camera presentation at every quality tier, `renderer/render_objects.rs` draws tier-specific objects and detailed river reflections, and `renderer/render_hud.rs` draws the HUD. High and Ultra are reported active only when reflection targets and the water shader are available; Ultra also requires the metallic and soft-shadow programs.
- `fx_audio/synth.rs` maps bounded game events to `CueBatch` values and schedules SDK playback through `FxAudio`.
- `fx_audio/camera.rs` derives camera presentation through `CameraRig` without affecting hitboxes; Dynamic Chase eases and banks during hops, requests wider framing for dock arrivals and third-stage surges, and sweeps on stage clear, while Arcade Overhead remains fixed. Camera movement is disabled in Attract and Paused. The shell maps the Core Camera Mode option and translates the rig result into the visuals-owned camera presentation.

## Constraints

- Target 120-320 lines per implemented Rust file, keep each `src/**/*.rs` file
  at or below 450 lines and each `tests/*.rs` file at or below 500 lines. Keep
  each function at or below 100 lines and `src/lib.rs` at or below 180 lines.
- Put all tests in `games/hopper-crossing/tests/*.rs`; do not add inline
  `#[cfg(test)]` modules under `src/`.
- Integration tests use the native `rlib`; the cartridge macro, SDK host entry
  point, raylib imports, and raylib window initialization are `wasm32`-only.
- Visuals own every GPU handle they allocate, including render targets,
  shaders, meshes, and models; gameplay, input, and the cartridge shell never
  own those handles. Visual resource construction must check allocations and
  fall back to the next lower quality tier, with direct-lit Low requiring no
  post-processing targets. Recreate size-dependent targets only after the
  replacement is ready, then release the old handles; release all remaining
  visual resources on scene teardown. The runtime HUD reports the active tier
  and, after a fallback, the requested tier as well.
- Preserve the 120-tick rewind horizon, 4,500-tick stage duration, lane speed
  constants, and the 7,872-byte `HCP3` save envelope.
- Keep HCP3 v1 history records at 64 bytes: encode lethal grace in player-flag
  bits 3-5 and buffered direction/age in bytes 62-63, retaining compatibility
  with earlier records whose reserved bytes and flag bits are zero.

## Test ownership

- `gameplay_smoke.rs` and `gameplay_rules.rs`: state and pure rule boundaries.
- `bot_determinism.rs`: repeatable ordinary input intents.
- `save_roundtrip.rs`: versioned codec round-trip and malformed input.
- `audio_camera.rs`: pure event-to-cue and snapshot-to-camera behavior.
