# Glimmer Circuit 3D Architecture

This scaffold separates deterministic game rules from presentation and effects.
The gameplay, visual, and sound/FX lanes own disjoint source trees and coordinate
through immutable snapshots and event values.

## Building blocks and ownership

| Domain | Owned modules | Responsibility |
| --- | --- | --- |
| Gameplay | `gameplay/state.rs` | Cohesive run, player, input, objective, enemy, timing, and stage-world state groups; grouped immutable run, timing, player, objective, and enemy snapshots. |
| Gameplay | `gameplay/entities.rs` | Integer board coordinates, directions, hunters, lights, ribbons, and gates. |
| Gameplay | `gameplay/input.rs` | Controller-agnostic mapping from sampled controls to gameplay input. |
| Gameplay | `gameplay/physics.rs` | Cardinal movement, junction snapping, distance checks, and turn-buffer limits. |
| Gameplay | `gameplay/rules.rs` | Fixed-tick state transitions, input edges, named gameplay tuning thresholds, phase ordering, and event production. |
| Gameplay | `gameplay/rules/enemies.rs` | Hunter targeting, Warden phases, ribbon lures, near misses, collisions, and respawns. |
| Gameplay | `gameplay/rules/objectives.rs` | Dew collection, combos, ribbon placement, gate charge/opening, and wave completion. |
| Gameplay | `gameplay/stages.rs` | Seeded board construction, deterministic pathfinding, layouts, seeds, and movement/timing constants. |
| Gameplay | `gameplay/bot.rs` | Deterministic attract route using the same public rules as a run. |
| Gameplay | `gameplay/save.rs` | The 144-byte `GLC1` state envelope and public save/load boundary. |
| Gameplay | `gameplay/save/decode.rs` | Save-state decoding, checksum and range validation, and state reconstruction. |
| Gameplay | `gameplay/save/record.rs` | Versioned persistent high-score and furthest-stage record. |
| Cartridge | `src/lib.rs` | SDK input/option synchronization, labels, save RAM/state hooks, and snapshot/event forwarding. |
| Visual Artist | `visuals/scene.rs` | Read-only scene assembly from `&GameSnapshot`; it cannot mutate gameplay. |
| Visual Artist | `visuals/meshes.rs`, `visuals/meshes/entities.rs` | Shared mesh resources and procedural geometry for the moth, sprites, gates, lights, and Warden. |
| Visual Artist | `visuals/meshes/world.rs`, `visuals/meshes/tuning.rs` | Board and glasshouse geometry with named mesh, animation, and effect tuning. |
| Visual Artist | `visuals/shaders.rs` | Matching GLES2 and GL33 shader variants; never pass GLES2 source to a GL33 core context. |
| Visual Artist | `visuals/lighting.rs` | Lighting shader lifetime and uniform setup; derives point-light positions and colors from `&GameSnapshot` without mutating gameplay state. |
| Visual Artist | `visuals/postfx.rs` | Quality-tier render targets, bloom, reflection, safe effect fallback, and point-light budgets (0/2/4/4 for Low/Medium/High/Ultra). |
| Visual Artist | `visuals/hud.rs` | Objective, score, heart, combo, ribbon, gate, and quality presentation. |
| Sound and FX | `fx_audio/synth.rs` | Pure gameplay-event-to-procedural-sound requests with cue limits and cooldowns. |
| Sound and FX | `fx_audio/camera.rs` | Pure snapshot/input-to-camera intent for overhead and chase views. |

`src/lib.rs` is only the cartridge adapter. It keeps SDK and raylib imports,
window setup, and `ferripak::game!` inside the `wasm32` module. Native
integration tests import the same public gameplay API without linking host
imports.

## Dependency and collaboration rules

1. `gameplay/` is deterministic and independent of `raylib`, `visuals`, audio,
   rendering state, and wall-clock time.
2. `visuals/` receives `&GameSnapshot` and may only derive presentation data.
   It does not own or change simulation state.
3. `fx_audio/` maps gameplay values to sound and camera requests without
   changing gameplay state, RNG, save bytes, or event order.
4. The cartridge shell forwards snapshots and gameplay events to presentation
   modules; dependencies do not point back into the shell.
5. Keep every `src/**/*.rs` file at or below 450 lines, target functions at or
   below 60 lines, and never exceed 100 lines. Put all tests in
   `games/glimmer-circuit/tests/*.rs`; do not add inline `#[cfg(test)]` modules
   under `src/`.
6. Preserve the research contract: fixed 60 Hz simulation, seeded deterministic
   rules, 23-by-21 board, four graphics tiers, validated 144-byte save state,
   and original procedural art and audio.

## Public seams

- `gameplay::GameState` owns mutable simulation state; `GameSnapshot` groups
  immutable run, timing, player, objective, and enemy views for visuals and
  camera selection.
- `gameplay::rules::step` is the sole simulation advancement entry point.
  `Gameplay::tick(InputFrame)` returns a `GameplayFrame` that keeps the
  immutable snapshot and ordered `GameEvent` values together for the shell.
- `gameplay::save` owns the state wire format and must reject invalid data
  without mutating a live state. In attract mode, an open gate keeps the
  `INTERMISSION_TIMER_BASE` timer sentinel until the attract loop resets.
- `visuals::Visuals::draw(&GameSnapshot)` and
  `fx_audio::FxAudio::update(&[GameEvent])` are cartridge-facing presentation
  seams. Their implementation remains local to their respective lanes.
