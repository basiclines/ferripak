# Starfall Bastion 3D architecture

This is the initial scaffold proposed for review by `3b. Architect`. It records the
domain boundaries and the files that actor work will implement; it is not a claim
that game behavior or platform parity is complete. `RESEARCH.md` remains the
source for the game's design constants and acceptance criteria.

## Ownership

| Domain | Owner | Files and responsibility |
| --- | --- | --- |
| Gameplay | Gameplay | `src/gameplay/` owns deterministic state, entities, rules, stage definitions, the QA bot and serialization. |
| Visuals | Visual Artist | `src/visuals/` owns presentation and reads domain state through `&GameSnapshot`; it does not mutate gameplay. |
| Sound and FX | Sound and FX | `src/fx_audio/` maps gameplay events to sound cues and camera presentation. It does not change simulation state. |
| Cartridge boundary | Planner / integrating actors | `src/lib.rs` samples SDK input, delegates to domains, and gates cartridge imports and exports to `wasm32`. |
| Verification | QA | `tests/*.rs` exercises public gameplay contracts and save serialization on the native host. |

## Dependency rules

- `gameplay` is deterministic domain code and must not import `raylib`, `visuals`,
  GPU handles, or presentation types.
- `visuals` receives `&GameSnapshot` and gameplay events as read-only inputs.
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

## Building blocks

```text
src/
├── lib.rs
├── gameplay/
│   ├── mod.rs
│   ├── state.rs
│   ├── entities.rs
│   ├── rules.rs
│   ├── physics.rs
│   ├── stages.rs
│   ├── bot.rs
│   └── save.rs
├── visuals/
│   ├── mod.rs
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
├── gameplay_smoke.rs
└── save_roundtrip.rs
```

The current gameplay and presentation functions are deliberately small compile
boundaries. Architect approval is required before creating actor sub-issues or
starting feature implementation on `game/starfall-bastion`.
