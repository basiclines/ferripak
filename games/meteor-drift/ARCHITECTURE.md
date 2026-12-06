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

## Dependency rules

```text
gameplay -> standard library only
visuals  -> gameplay::GameSnapshot (read-only)
fx_audio -> gameplay::GameEvent (pure mapping)
shell    -> gameplay + visuals + fx_audio + Ferripak SDK + raylib on wasm32
```

Gameplay must not import `raylib`, `visuals`, or `fx_audio`. Visual code receives
snapshots by shared reference and cannot mutate simulation state. Audio and
camera choices are derived from events and do not feed back into gameplay.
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
  `RESEARCH.md`. The initial codec covers only scaffold state; the gameplay
  lane must complete entity, bot, validation, and corruption handling before
  QA.

## Building blocks

```text
src/
  lib.rs
  gameplay/
    mod.rs
    state.rs
    entities.rs
    rules.rs
    physics.rs
    stages.rs
    bot.rs
    save.rs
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
  gameplay_smoke.rs
  save_roundtrip.rs
```
