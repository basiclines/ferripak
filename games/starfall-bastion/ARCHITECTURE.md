# Starfall Bastion 3D architecture

This is the initial scaffold proposed for review by `3b. Architect`. It records the
domain boundaries and the files that actor work will implement; it is not a claim
that game behavior or platform parity is complete. `RESEARCH.md` remains the
source for the game's design constants and acceptance criteria.

## Ownership

| Domain | Owner | Files and responsibility |
| --- | --- | --- |
| Gameplay | Gameplay | `src/gameplay/` owns deterministic grouped state, entities, combat, rules, stage definitions, the QA bot, serialization and bounded event output. |
| Visuals | Visual Artist | `src/visuals/` owns presentation and reads domain state through `&GameSnapshot`; it accepts resolved presentation settings and does not sample SDK input or mutate gameplay. |
| Sound and FX | Sound and FX | `src/fx_audio/` maps gameplay events to sound cues and camera presentation. It does not change simulation state. |
| Cartridge boundary | Planner / integrating actors | `src/lib.rs` samples and normalizes SDK input, synchronizes Core Options, resolves presentation settings, delegates to domains, and gates cartridge imports and exports to `wasm32`. |
| Verification | QA | `tests/*.rs` exercises public gameplay contracts and save serialization on the native host. |

## Dependency rules

- Dependencies flow outward from the cartridge shell: `lib.rs` orchestrates
  `gameplay`, `visuals`, and `fx_audio`; `visuals` and `fx_audio` consume
  gameplay snapshots/events but never call back into gameplay. Gameplay has no
  dependency on either presentation domain.
- `gameplay` is deterministic domain code and must not import `raylib`, `visuals`,
  GPU handles, or presentation types.
- `visuals` receives `&GameSnapshot`, gameplay events and resolved presentation
  settings as read-only inputs; SDK input and Core Option synchronization stay
  in `lib.rs`.
- `fx_audio` is a pure event-to-cue / camera-presentation boundary. Audio and
  camera state must never feed back into gameplay.
- `lib.rs` is the only cartridge integration boundary. The `raylib` dependency,
  `InitWindow`, and `ferripak::game!` are gated to `wasm32`; native `rlib` tests
  must not link host imports.
- Keep each `src/**/*.rs` file at or below 450 lines and each function at or below
  100 lines. Split cohesive domain responsibilities rather than growing a
  monolithic module.
- Do not add `#[cfg(test)]` inside `src/**/*.rs`. Put all tests in
  `games/starfall-bastion/tests/*.rs`.

## Public contracts

| Boundary | Public types | Public entry points |
| --- | --- | --- |
| Gameplay state | `GameSnapshot`, `ProgressionState`, `PlayerState`, `CombatState`, `FormationState`, `EntityState`, `GameState`, `Polarity` | `gameplay::advance` |
| Event output | `GameEvent`, `GameEvents` | `gameplay::advance_into` |
| Gameplay building blocks | `Interceptor`, `FormationUnit`, `Projectile`, `ShieldCell`, `StageDefinition`, `QaBot`, `InputFrame` | `gameplay::save::{encode, decode}` |
| Visual presentation | `QualityTier`, `Scene`, `EffectPass`, `HudSnapshot`, `Silhouette` | `visuals::hud::snapshot` |
| Audio and camera | `SoundCue`, `CameraMode` | `fx_audio::synth::cue_for`, `CameraMode::next` |
| Cartridge persistence | `SaveError` | `gameplay::save::{encode, decode}` |

`GameSnapshot` is the mutable simulation aggregate and is advanced through
`gameplay::advance` or the caller-owned-buffer variant `gameplay::advance_into`.
It groups stage and score progression, player controls and status, combo state,
formation state, and entity collections into focused sub-structures.
Presentation receives shared references and derived values; it must not own or
mutate authoritative state. Public domain contracts stay independent of raylib
and GPU handles so native integration tests can exercise them directly.

## Building blocks

```text
src/
├── lib.rs
├── gameplay/
│   ├── mod.rs
│   ├── state.rs
│   ├── entities.rs
│   ├── events.rs
│   ├── combat.rs
│   ├── input.rs
│   ├── rules.rs
│   ├── physics.rs
│   ├── stages.rs
│   ├── bot.rs
│   └── save.rs
├── visuals/
│   ├── mod.rs
│   ├── arena.rs
│   ├── effects.rs
│   ├── scene.rs
│   ├── meshes.rs
│   ├── shaders.rs
│   ├── postfx.rs
│   └── hud.rs
└── fx_audio/
    ├── mod.rs
    ├── synth.rs
    └── camera.rs
tests/
├── gameplay_rules.rs
├── bot_determinism.rs
├── combat_scoring.rs
├── events_no_alloc.rs
├── gameplay_timing.rs
└── save_roundtrip.rs
```

Gameplay rule, deterministic bot, and save serialization contracts are exercised
by the external integration suites shown above. Event output is bounded and
reusable without heap allocation. Presentation modules remain separate from the
simulation domain.
