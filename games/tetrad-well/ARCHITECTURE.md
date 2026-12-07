# Tetrad Well 3D Architecture

This scaffold proposes the module boundaries for the research in
[`RESEARCH.md`](RESEARCH.md). It is an architecture-review candidate, not a
playable game. Gameplay rules, rendering, audio, and the final save format are
left for their owning lanes after Architect approval.

## Ownership

| Domain | Owner | Modules |
| --- | --- | --- |
| Gameplay | Gameplay | `gameplay::{state,entities,rules,physics,stages,bot,save}` |
| Rendering | Visual Artist | `visuals::{scene,meshes,shaders,postfx,hud}` |
| Sound and presentation FX | Sound and FX | `fx_audio::{synth,camera}` |

`src/lib.rs` is a thin Ferripak adapter. It translates host input and lifecycle
calls, advances gameplay, and passes an immutable `&GameSnapshot` to visuals.
The host adapter, not gameplay, schedules generated samples with the SDK.

## Dependency rules

- `gameplay/` is deterministic domain code: no `raylib`, `visuals`, wall-clock
  reads, or rendering callbacks.
- `visuals/` may read `&GameSnapshot`; it must not mutate gameplay state.
- `fx_audio/` maps domain events to bounded sound samples and camera/effect
  presentation state. It does not own gameplay rules or rendering resources.
- `lib.rs` owns host input/option synchronization and orchestrates calls into
  the domains. `visuals/` may depend on gameplay snapshot types, but gameplay
  must never depend on visuals or FX/audio.
- `raylib` is a `wasm32`-only dependency. The cartridge adapter and
  `ferripak::game!` registration are also `wasm32`-only so native `rlib`
  integration tests do not link host imports.

## Public contracts

- `gameplay::Gameplay` owns mutable simulation state. `tick()` advances one
  deterministic frame and returns a `GameSnapshot`; `snapshot()` returns the
  same read-only projection without advancing simulation. `GameMode` and
  `GameSnapshot` are gameplay-owned value types.
- `gameplay::save::{SaveState, SaveError}` own the provisional save-codec
  boundary. Replace its schema with the researched v1 format before gameplay
  implementation; do not make renderer or audio state part of the save.
- `visuals::Visuals::draw(&GameSnapshot)` consumes snapshots without changing
  them. Its implementation owns and explicitly releases any GPU resources.
- `fx_audio::SoundEvent` is the event vocabulary; `FxAudio` owns presentation
  cooldowns and `CameraMode`. Synthesis consumes events and returns bounded
  samples; only the wasm host adapter schedules them through the SDK.
- No public traits are needed in this scaffold. Keep domain-facing APIs small
  and value-oriented; introduce traits only for a concrete tested seam.

## File and test limits

- Target 120-320 lines per source file; keep every `src/**/*.rs` file at or
  below 450 lines and every `tests/*.rs` file at or below 500 lines.
- Target functions at or below 60 lines; the hard ceiling is 100 lines.
- Keep `src/lib.rs` at or below 180 lines.
- Put tests in `tests/*.rs`; do not put inline `#[cfg(test)]` modules or
  `#[test]` functions in production `src/**/*.rs` files.
- The initial integration tests validate public gameplay access and the
  provisional save-codec seam. The codec is not the final format: before
  gameplay is implemented, replace or extend it to satisfy the versioned
  `TWD3` format and validation requirements in `RESEARCH.md`.

## Proposed source layout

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
