# Hopper Crossing 3D Architecture

This is the initial modular scaffold for Hopper Crossing 3D. It defines
ownership and dependency boundaries; game behavior and rendering are developed
in the domain modules after architecture review.

## Ownership

| Domain | Owned paths | Responsibility |
| --- | --- | --- |
| Gameplay | `src/gameplay/*`, `tests/gameplay_*.rs`, `tests/bot_*.rs`, `tests/save_*.rs` | Deterministic state, entities, fixed-tick rules, stages, attract intents, and save data |
| Visual Artist | `src/visuals/*` | Read-only presentation of `&GameSnapshot`, generated geometry, shaders, effects, and HUD |
| Sound and FX | `src/fx_audio/*`, `tests/audio_*.rs` | Pure gameplay-event-to-cue mapping and camera presentation; feature-copy entry in `memory/features/built-in-games.md` |
| Cartridge shell | `src/lib.rs` | SDK lifecycle, input bridge, and dispatch to the domain modules |

Gameplay has no dependency on raylib or visuals. Visuals only read gameplay
snapshots and never mutate simulation state. Sound and FX consume events and
snapshots without changing gameplay. The shell is the sole integration point;
raylib and window initialization are compiled only for `wasm32`.

## Module map

- `gameplay/state.rs` owns modes, transitions, and immutable snapshots.
- `gameplay/entities.rs` owns grid coordinates and simulation entities.
- `gameplay/rules.rs` owns fixed-step input and rule transitions.
- `gameplay/stages.rs` owns lane profiles and deterministic wave scaling.
- `gameplay/bot.rs` emits ordinary input intents for attract play.
- `gameplay/save.rs` owns the versioned persistent-data envelope and validation.
- `visuals/scene.rs` composes a read-only scene frame.
- `visuals/meshes.rs` describes shared and tier-specific geometry.
- `visuals/shaders.rs` contains GLES2-compatible shader sources.
- `visuals/postfx.rs` selects effects and explicit lower-tier fallback.
- `visuals/hud.rs` derives presentation data from a snapshot.
- `fx_audio/synth.rs` maps bounded game events to sound cues.
- `fx_audio/camera.rs` derives camera presentation without affecting hitboxes.

## Constraints

- Keep each `src/**/*.rs` file at or below 450 lines and each function at or
  below 100 lines. Keep `src/lib.rs` at or below 180 lines.
- Put all tests in `games/hopper-crossing/tests/*.rs`; do not add inline
  `#[cfg(test)]` modules under `src/`.
- Integration tests use the native `rlib`; the cartridge macro, SDK host entry
  point, raylib imports, and raylib window initialization are `wasm32`-only.
- Preserve the researched 120-tick rewind horizon, 4,500-tick stage duration,
  lane speed constants, and the 7,872-byte `HCP3` save envelope when those
  systems are implemented.

## Test ownership

- `gameplay_smoke.rs` and `gameplay_rules.rs`: state and pure rule boundaries.
- `bot_determinism.rs`: repeatable ordinary input intents.
- `save_roundtrip.rs`: versioned codec round-trip and malformed input.
- `audio_camera.rs`: pure event-to-cue and snapshot-to-camera behavior.
