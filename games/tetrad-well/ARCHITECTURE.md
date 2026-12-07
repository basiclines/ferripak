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
- `lib.rs` is the only composition point between the three domains and Ferripak.
- `raylib` is a `wasm32`-only dependency. The cartridge adapter and
  `ferripak::game!` registration are also `wasm32`-only so native `rlib`
  integration tests do not link host imports.

## File and test limits

- Keep every `src/**/*.rs` file at or below 450 lines and every function at or
  below 100 lines; split by responsibility when a limit is approached.
- Keep `src/lib.rs` at or below 180 lines.
- Put all tests in `tests/*.rs`; do not add inline `#[cfg(test)]` modules under
  `src/`.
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
