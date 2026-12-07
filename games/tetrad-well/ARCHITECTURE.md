# Tetrad Well 3D Architecture

This document defines the module boundaries for the research in
[`RESEARCH.md`](RESEARCH.md). The gameplay simulation, TWD3 v1 save codec and
four-tier renderer, event-driven audio synthesis, camera modes and presentation
FX are implemented under `src/`. Remaining QA includes the deterministic
1,800-frame bot trace and four-tier screenshots; broader platform/frontend
parity remains unverified.

## Ownership

| Domain | Owner | Modules |
| --- | --- | --- |
| Gameplay | Gameplay | `gameplay::{state,entities,rules,physics,actions,progression,stages,bot,bot::tuning,save}` |
| Rendering | Visual Artist; Sound and FX owns presentation effects | `visuals::{scene,meshes,shaders,postfx,hud,effects}` |
| Sound and presentation FX | Sound and FX | `fx_audio::{synth,camera}` |

`gameplay::actions` owns input-driven movement, shard rotation and hold, gravity
redirection, and shockwaves. `gameplay::progression` owns gravity and lock
timing, lock resolution, clear/cascade scoring, and stage advancement.

`src/lib.rs` is a thin Ferripak adapter. It translates host input and lifecycle
calls, advances gameplay, and passes an immutable `&GameSnapshot` to visuals.
The host adapter, not gameplay, schedules generated samples with the SDK.

## Dependency rules

- `gameplay/` is deterministic domain code: no `raylib`, `visuals`, wall-clock
  reads, or rendering callbacks.
- `visuals/` may read `&GameSnapshot`; it must not mutate gameplay state.
- `visuals::effects::VisualEffects` reads the gameplay snapshot and event flags
  to update particle and flash presentation state only. It never mutates the
  simulation.
- `visuals::Visuals::draw` selects Low, Medium, High or Ultra from the Core
  quality setting, defaults to High, and cycles locally with Select. A
  post-processing or shader resource failure lowers the active tier and
  identifies the fallback in the HUD.
- R3 toggles reduced motion without adding gameplay input or save-state data.
  When enabled, Ultra camera orbit, animated light pulses, background sway and
  clear sparkles stop; the HUD shows the setting and R3's Controls label names
  the toggle.
- Low renders the lit well to a full-resolution scene target and presents it
  without post-processing; if that target is unavailable, it draws directly as
  a fallback. Medium adds quarter-resolution bloom and grading; High adds a
  half-resolution reflection target and bloom; Ultra keeps High effects and
  adds detailed mineral meshes, metallic highlights, soft contact shadows and
  restrained camera motion.
- Visual render targets are recreated on resolution changes and released with
  their shaders and models. The read-only snapshot remains the only gameplay
  input to rendering.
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
- `gameplay::save` owns the TWD3 v1 save-state codec and TWH1 high-score
  record. Save states contain a 20-byte header and 416-byte deterministic
  payload; persistent high scores use Ferripak save RAM. Presentation state is
  never serialized. Since combo is capped at 255, its 16-bit payload word uses
  the low byte for combo and the high byte for the current 0-9 stage-layer
  progress.
- `visuals::Visuals::draw(&GameSnapshot)` consumes snapshots without changing
  them. Its implementation owns and explicitly releases any GPU resources.
- `gameplay::entities::GameEvent` defines the event vocabulary; `synth` and
  `camera` consume its event flags directly. `FxAudio` owns presentation
  cooldowns and `CameraMode`; synthesis returns bounded sound cues, and only
  the wasm host adapter schedules them through the SDK.
- No public traits are needed in this scaffold. Keep domain-facing APIs small
  and value-oriented; introduce traits only for a concrete tested seam.

## File and test limits

- Target 120-320 lines per source file; keep every `src/**/*.rs` file at or
  below 450 lines and every `tests/*.rs` file at or below 500 lines.
- Target functions at or below 60 lines; the hard ceiling is 100 lines.
- Keep `src/lib.rs` at or below 180 lines.
- Put tests in `tests/*.rs`; do not put inline `#[cfg(test)]` modules or
  `#[test]` functions in production `src/**/*.rs` files.
- Integration tests cover deterministic rules, bot progress, save-state
  validation and round trips. Keep new tests in the cartridge's `tests/`
  directory.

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
    actions.rs
    progression.rs
    stages.rs
    bot.rs
    bot/
      tuning.rs
    save.rs
  visuals/
    mod.rs
    scene.rs
    meshes.rs
    shaders.rs
    postfx.rs
    hud.rs
    effects.rs
  fx_audio/
    mod.rs
    synth.rs
    camera.rs
tests/
  gameplay_rules.rs
  bot_determinism.rs
  save_roundtrip.rs
```
