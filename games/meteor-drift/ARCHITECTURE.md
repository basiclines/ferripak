# Meteor Drift 3D architecture

This scaffold establishes the module boundaries for the clean-room game in
[#54](https://github.com/basiclines/ferripak/issues/54). `RESEARCH.md` is the
behavior and tuning contract; the gameplay, rendering, and sound systems are
implemented in their own lanes after this architecture is approved.

## Ownership

| Domain | Owned paths | Responsibility |
| --- | --- | --- |
| Gameplay | `src/gameplay/**`, `tests/gameplay_*.rs`, `tests/bot_*.rs`, `tests/save_*.rs` | Deterministic state, input, entities, rules, physics, waves, bot, and save validation |
| Visual Artist | `src/visuals/**` | Read-only presentation derived from `&GameSnapshot`; owns meshes, shaders, post-processing, and HUD |
| Sound and FX | `src/fx_audio/**`, `tests/audio_*.rs` | Pure mapping from gameplay events to sound cues and camera effects |
| Cartridge shell | `src/lib.rs` | WASM-only SDK entry point, input/save boundary, and forwarding snapshots/events to presentation |

## Module contract

| Module | Key types and functions | Contract |
| --- | --- | --- |
| `gameplay::state` | `GameState`, `ArenaState`, `CombatState`, `BotState`, `EntityPools`, `GameMode`, `InputFrame`, `GameSnapshot`, `GameEvent` | Owns serializable deterministic simulation values. `GameState` groups arena radius/timing under `ArenaState`, combo/cooldowns/charge under `CombatState`, autoplay mode/timer under `BotState`, and meteor/shot/core collections under `EntityPools`; entity values remain in `Skiff`, `Meteor`, `Shot`, and `GravityCore`. Snapshots and tick events use inline fixed-capacity lists to avoid frame-loop allocations. |
| `gameplay::input` | `pub(crate) PAUSE_BUTTON`, `FIRE_BUTTON`, `BURST_BUTTON`, `SELECT_BUTTON`, `START_BUTTON`, `has_player_input`, `edges`, `mask` | Owns RetroPad button masks, pressed-edge detection, and player-input presence checks; its helpers are crate-private. |
| `gameplay::entities` | `Skiff`, `Meteor`, `Shot`, `GravityCore` | Owns simulation entity data only; no presentation or host handles. |
| `gameplay::rules` | `step(&mut GameState, InputFrame) -> GameSnapshot` | Orchestrates mode transitions and one deterministic simulation tick. |
| `gameplay::combat` | Player actions, projectile hits, scoring, meteor splits | Owns weapon actions and combat resolution, including hit rewards and entity creation. |
| `gameplay::arena` | Ship collision, life loss, boundary progression | Owns collision damage and contracting-arena progression. |
| `gameplay::tuning` | Shared gameplay thresholds, radii, and reward values | Defines shared tuning values for combat, stage progression and meteor wave/spawn composition, entity breakup, and gravity-core radii reused by save validation. |
| `gameplay::physics` | `apply_controls(&mut Skiff, InputFrame)` and brake scale constants | Applies input-driven motion using named tuning values. |
| `gameplay::bot` | `input_for_tick(seed, tick) -> InputFrame` | Produces deterministic demo input. |
| `gameplay::stages` | `opening_meteors(wave)`, `is_corefront(wave)` | Exposes deterministic wave setup decisions. |
| `gameplay::save` | `SAVE_SIZE`, `encode(&GameState)`, `decode(&[u8])` | Encodes and validates the documented fixed save envelope. Grouping Rust state fields does not change the payload offsets or schema version. |
| `visuals::scene` | `SceneFrame`, `build(&GameSnapshot)` | Builds a render-neutral scene description. This module owns GPU resource lifetime: its scene resource owner must release every allocated GPU object explicitly during cleanup and on rebuild. |
| `visuals::meshes` | `MeteorSize`, `MeshProfile`, `profile(...)` | Selects render mesh profiles without changing gameplay collision. |
| `visuals::shaders` | `ShaderProfile`, `PROFILES` | Declares supported shader profiles; GLES2 remains the baseline. |
| `visuals::postfx` | `QualityTier`, `PostFxPlan`, `plan(...)` | Selects presentation-only post-processing. |
| `visuals::hud` | `HudState`, `state(&GameSnapshot)` | Derives HUD data from a shared snapshot. |
| `fx_audio::synth` | `Cue`, `cue_for(GameEvent)` | Maps gameplay events to sound cues without mutating simulation state. |
| `fx_audio::camera` | `CameraMode`, `CameraPlan`, `plan(...)` | Derives camera intent from the selected mode and skiff state. |

## Dependency rules

```text
gameplay -> standard library only
visuals  -> gameplay::GameSnapshot (read-only)
fx_audio -> gameplay::GameEvent (pure mapping)
shell    -> gameplay + visuals + fx_audio + Ferripak SDK + raylib on wasm32
```

Gameplay must not import `raylib`, `visuals`, or `fx_audio`. Visual code receives
snapshots by shared reference and cannot mutate simulation state. GPU handles
remain in `visuals::scene` resource ownership and are explicitly released there;
they never enter `GameSnapshot` or save state. Audio and camera choices are
derived from events and do not feed back into gameplay.
`raylib` is a `wasm32`-only dependency; host integration tests link the `rlib`
without importing graphics host functions.

## File and test limits

- Keep every `src/**/*.rs` file at or below 450 lines and every function at or
  below 100 lines.
- Keep all tests in `games/meteor-drift/tests/*.rs`; do not add inline
  `#[cfg(test)]` modules under `src/`.
- Add focused integration tests by domain, with gameplay and save checks
  independent of graphics and host imports.
- The save envelope is 16 header bytes plus the fixed 8,192-byte payload from
  `RESEARCH.md`. The codec covers simulation and entity state, validates the
  payload checksum and invariants, and stores the best score in a separate
  versioned record.

## Building blocks

```text
src/
  lib.rs
  gameplay/
    mod.rs
    state.rs
    input.rs
    entities.rs
    rules.rs
    combat.rs
    arena.rs
    physics.rs
    stages.rs
    bot.rs
    save.rs
    tuning.rs
  visuals/
    mod.rs
    scene.rs
    meshes.rs
    shaders.rs
    postfx.rs
    hud.rs
  fx_audio/
    mod.rs
    synth.rs
    camera.rs
tests/
  gameplay_rules.rs
  bot_determinism.rs
  save_roundtrip.rs
```
