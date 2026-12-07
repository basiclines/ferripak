# Starfall Bastion 3D — REA Specification

**Issue:** [#23 — Daily Game #2 (2026-12-04)](https://github.com/basiclines/ferripak/issues/23)

**Branch:** `game/starfall-bastion`, created from `origin/main`

**Working title:** Starfall Bastion 3D

**Purpose:** An original Ferripak Core fixed-shooter that translates classic formation-shooter pacing into a 3D trench defense game.

## 1. Reference Deconstruction & Original Twist

### Clean-room reference

Use the *structural* lessons of two fixed-shooter classics, not their art, layouts, character designs, sound, text, or names:

- **Space Invaders:** one laterally constrained defender, a formation that becomes more urgent as enemies are removed, readable enemy fire, and destructible cover. Its signature pacing is the accelerating remainder of a formation; the classic's observed acceleration is hardware-dependent, so it has no portable per-frame constant to reproduce.
- **Galaga:** staged enemy waves, formation entries followed by diving attacks, a durable leader that requires multiple hits, and a risky capture/rescue trade that can improve the player's firepower. The official Nintendo manual describes capture and rescue of the fighter, and the two-hit boss; see [Nintendo's Galaga manual](https://www.nintendo.co.jp/clv/manuals/en/pdf/CLV-P-NABNE_en.pdf). The [StrategyWiki gameplay reference](https://strategywiki.org/wiki/Galaga/Gameplay) describes formation, dive, and capture patterns.

These are behavioral references, not source-code or timing specifications. Their arcade timing depends on hardware and original game state. The concrete frame values below are **Starfall's normative design constants**, selected to preserve that pressure-and-release rhythm deterministically at Ferripak's 60 updates per second; do not describe them as recovered original ROM constants.

### Starfall's tactical twist

The interceptor protects a voxel bastion rather than an abstract row of lives. Enemy bolts can chip or remove individual shield cells; a gap exposes the bastion core and shortens the player's remaining recovery time. The player can toggle between Solar and Void polarity. Absorbing a matching-color bolt near the interceptor charges a Bastion Mega-Beam, while switching too late leaves the bolt dangerous and switching too early spends a short cooldown. Firing the beam clears a narrow trench through enemies **and** shield cells, making an emergency escape and a future attack lane at the cost of cover.

This keeps the familiar choices legible: clear an attacker now, preserve a useful shield column, or deliberately trade cover for charge and a high-value beam. No classic formations, enemy silhouettes, sprites, levels, names, UI, dialogue, or music are to be copied. Build new geometric silhouettes, procedurally authored wave patterns, original palettes, and generated sound.

### Fixed simulation and pacing constants

All authoritative simulation uses integer 60 Hz ticks; no wall-clock delta or render-quality setting affects rules.

| System | Normative value |
| --- | --- |
| Arena | 15.0 world units wide (`x = -7.0..7.0` rail), 30.0 deep (`z = -12.0..18.0`); bastion is at `z = +12.0`, interceptor rail at `z = -8.0`. |
| Interceptor | Horizontal acceleration `0.045 units/tick²`, max speed `0.32 units/tick`, neutral drag `0.82/tick`, braking precision cap `0.11 units/tick`. Clamp position to the rail; clamp velocity after acceleration. |
| Aim and movement | Primary bolts travel `0.42 units/tick`; friendly fire interval is 7 ticks, maximum 3 active friendly bolts. D-pad left/right and left-stick X combine then clamp to `[-1, 1]`; apply SDK deadzone `0.18`. |
| Formation | Standard wave begins with 40 units in five asymmetrical offset bands with counts `[6, 8, 10, 8, 8]`; later stages may add bands up to a 56-unit cap. Initial horizontal speed is `0.012 units/tick`; each destroyed unit adds `0.00065`, each completed wave adds `0.0015`; clamp at `0.055 units/tick`. A side contact reverses direction and advances the formation `0.35 units` toward the bastion. Generate new band offsets per stage; do not reproduce a reference game's fixed formation map. |
| Dive / hostile bolts | After a 30-tick warning, one diver makes a 90-tick deterministic pass: `x(t)=x0+2.4*sin(2πt/90)`, `z(t)=z0-24*sin(πt/90)` for `t=0..90`; then returns to formation. Hostile bolts launch at `0.13 units/tick` toward the interceptor's X at launch and travel toward decreasing Z. |
| Attack tempo | Standard volley interval starts at 105 ticks. Subtract 2 ticks per cleared wave and 1 tick per 5 destroyed enemies; clamp to 42 ticks. Never have more than 12 active enemy bolts. |
| Phasing | B toggles polarity on press edge; L selects Void and R selects Solar on press edge. Phase cooldown is 8 ticks. A matching bolt within 1.1 units is absorbed and adds 12 charge; a mismatched hit removes one life. Charge decays by 1 every 120 ticks while not gaining charge. |
| Mega-Beam | Y is edge-triggered and fires only at 100/100 charge. It crosses the arena in 18 ticks, clears one 1.2-unit-wide column of enemies, and removes shield cells along that lane. Refill charge only from matching absorptions (12 each) and award at most 12 points for a beam kill. |
| Damage and recovery | Three lives. A hit grants 90 ticks of invulnerability; a new stage begins with 45 ticks of spawn grace. Lives reach zero -> `GameOver`. Invulnerability blocks damage but does not stop enemy movement or fire. Hit-stop presentation is 2 ticks for a normal kill, 4 for a leader armor break, and 6 for interceptor damage; simulation and timers continue. |
| Score and waves | Formation kill 10 points, diving kill 20, leader segment 100; clear bonus is `remaining shield integrity * 10 + lives * 100`. Each stage has three standard waves and a leader on wave 4. Standard-wave clear enters a 60-tick intermission; leader clear enters a 150-tick stage transition, then increments stage and restarts at wave 1 with one extra band up to 7, increasing attack rate under the clamps above. |
| Input forgiveness | Buffer fire/beam/polarity edges for 8 ticks across `Title`/`StageClear` transitions; discard repeated held-button edges after load. Hit-stop is presentation-only: normal kill 2 ticks, leader armor break 4, interceptor damage 6; simulation timers and input still advance. |

Seed the wave generator with a fixed nonzero `u32` and advance it only on authoritative spawn decisions. The first wave has no random entry order; later spawn lanes and bolt patterns are generated from that seed. No gameplay tuning, enemy count, timer, collision, or RNG state may depend on graphics tier, camera mode, bot enablement, audio, or frame-wall-time.

## 2. Entities, Narrative Context & Ergonomics

### Fiction and entities

The last autonomous interceptor guards a solar bastion above a collapsing star. The bastion is a tactical structure, not a narrated character. The HUD uses short neutral callouts (`WAVE`, `CORE`, `POLARITY`, `CHARGE`, `LIVES`) and no voiced dialogue.

- **Interceptor:** one rail-constrained player craft; horizontal position/velocity, lives, phase polarity, phase cooldown, beam charge, invulnerability, and a 3-slot friendly-bolt pool.
- **Formation unit:** original prism, needle, or bulwark geometry; grid lane, row, hit points, formation/dive mode, and a deterministic dive/attack timer. Standard units have 1 hit point; bulwarks have 2 and score double.
- **Leader:** enters every fourth wave; three independently targetable armor cells, each requiring two hits. It telegraphs a sweeping pass for 30 ticks before its 90-tick dive; each removed cell changes its attack lane. No capture beam or rescues are reproduced.
- **Enemy bolt:** Solar or Void projectile; fixed origin, velocity, polarity and lifetime. At most 12 exist simultaneously. Matching phase absorbs; otherwise it damages the interceptor.
- **Bastion:** 7 columns by 5 depth rows of destructible shield cells plus a core. Individual cells have 2 integrity. Resolve each bolt's impact cell from its fixed-point X column and the crossed Z row plane; adjacent row planes are 48 Q8.8 units apart, and simulation tick does not affect targeting. A hole lets later bolts pass through to deeper rows. The run ends when the interceptor loses all lives, not from an unannounced immediate core collision.
- **Mega-Beam:** a player-triggered attack that resolves against a deterministic column at its origin; it can clear a lane in both the attacking formation and bastion cover.

### State machine

- **`Title` / Attract:** show a looping 30-second deterministic demo built from the same rules and fixed seed. A or START edge enters `Playing`; reset returns here. Attract simulation is marked non-recording and cannot alter score, persistent best, or game-over state.
- **`Playing`:** ordinary movement, attacks, score, damage and wave timers. Defeating the final unit/leader transitions to `StageClear`; losing the final life transitions to `GameOver`. START edge enters `Paused`; no simulation ticks advance while paused.
- **`StageClear`:** show the clear bonus and count down 60 ticks after a standard wave or 150 after the leader. On a leader clear, repair up to 3 integrity points in the lowest-index damaged cells. A or START skips the remainder; then start the next wave, or next stage after a leader, in `Playing`. START can pause this state.
- **`Paused`:** freeze all simulation and timers. START resumes the exact prior state. SELECT remains available to change visual quality without advancing gameplay.
- **`GameOver`:** freeze the run and show score/best. A or START edge begins a fresh run; reset returns to `Title`.

All transitions are explicit events. There is no implicit state change on renderer failure, audio saturation, bot input, or save decoding error.

### RetroPad ergonomics

| Input | Action |
| --- | --- |
| D-pad Left/Right | Move along the rail; left/right movement is independent of fire. |
| Left analog stick X | Same movement as D-pad; deadzone `0.18`, rescaled with `ferripak::apply_deadzone`. Combined digital and analog input clamps to the same `[-1, 1]` command, so either device has identical endpoints. |
| A (held) | Fire primary pulse cannons; press/hold repeats at the 7-tick cadence. Confirms start/restart. |
| B (edge) | Toggle Solar/Void phase. |
| X (edge) | Cycle Arcade Trench -> Dynamic Chase -> Cockpit. |
| Y (edge) | Fire Mega-Beam at full charge. |
| L (edge) / R (edge) | Direct-select Void / Solar phase, respectively; does not toggle unpredictably. |
| START (edge) | Start, pause, resume, or restart from GameOver as appropriate. |
| SELECT (edge) | Cycle FX quality. Register `ferripak::set_button_label(0, SELECT, "Cycle FX Quality")`. |

Every action uses rising-edge detection except A's repeating fire. Maintain previous raw button bits separately from the gameplay command; rebaseline them on load so a held button cannot cause a phantom beam, phase switch, or pause. Sample keyboard-equivalent D-pad and analog movement through the SDK; no raylib types are allowed in gameplay modules.

### Deterministic save-state contract

Expose `STATE_CAPACITY = 936` and encode exactly 936 bytes (all unused/reserved bytes are zero). Little-endian, fixed-point authoritative fields only; no pointers, `Vec` layout, float NaNs, renderer handles, shader data, camera matrices, wall-clock values, or audio voices.

| Bytes | Contents |
| --- | --- |
| `0..4` | ASCII magic `SFB3`. |
| `4..6` | Format version `u16`, currently 1. |
| `6..8` | Encoded byte count `u16`, exactly 936. |
| `8..12` | CRC-32/ISO-HDLC over bytes `16..936`; reject mismatch before decode. |
| `12..16` | Simulation tick `u32`; wraps modulo 2^32 and is part of deterministic state. |
| `16..64` | Fixed global payload. Byte offsets: state, paused-from, flags, polarity, stage, wave, lives, combo multiplier, invulnerability, phase cooldown, beam charge, fire cooldown, launch buffer, beam buffer (`16..30`); score `u32` (`30..34`); best `u32` (`34..38`); interceptor X and velocity signed Q16.16 (`38..46`); combo age `u8` (`46`); state timer `u16` (`47..49`); gameplay RNG `u32` (`49..53`); shield integrity for 35 cells, one 2-bit value per cell (`53..62`); reserved zero bytes (`62..64`). Stage and wave are `u8` and saturate at 255; higher progression uses the capped difficulty rules. |
| `64..736` | 56 fixed enemy records, 12 bytes each: flags, hit points/type, lane, row, signed Q8.8 X/Z/VX, and `u16` action timer. Vertical velocity is derived from the validated mode. |
| `736..880` | 12 fixed enemy-bolt records, 12 bytes each: flags/polarity, signed Q8.8 X/Z/VX/VZ, and `u16` lifetime. |
| `880..916` | 3 fixed friendly-bolt records, 12 bytes each: active flag, reserved byte, signed Q8.8 X/Z/VX/VZ, and `u16` lifetime. |
| `916..936` | Reserved zero bytes for forward-compatible deterministic fields. |

Decoder validates magic, version, exact length, CRC, reserved bytes/bits, enum ranges, pool counts, bounds, lives/charge limits, timer ranges and nonzero RNG before replacing live state. Any failure returns `false` without partially changing gameplay. Encode/decode tests must establish byte-for-byte roundtrip and that two restored simulations produce the same next 1,800 ticks and events. Visual-only FX, camera, transient particles and audio are reconstructed/reset after load; they never feed back into rules.

## 3. Four Graphics Quality Tiers

At startup and during play, read `ferripak::quality()` (`Quality::Low | Medium | High | Ultra`) and map its value to the active preset; `None` starts at High. Track the last observed Core Option value: only a changed non-`None` value overrides the local preset. Edge-trigger SELECT cycles that local preset Low -> Medium -> High -> Ultra -> Low and refreshes the HUD; a later external Core Option change may override it again. Display the actual active tier, not just the requested tier. Reuse Snake 3D FX's demonstrated pattern: set the label in `Game::start`, track held-button edges, synchronize `ferripak::quality()`, and resize targets when `ferripak::screen_size()` changes.

Shaders are GLSL ES 1.00 (`#version 100`) and GLES2-safe: `attribute`/`varying`, `texture2D`, `gl_FragColor`, bounded uniform counts, no geometry shaders, no SSBOs, no compute, and no desktop-only syntax. Keep the same source valid for the repository's GL33 compatibility translation path. Compile failure, missing render target, or incomplete framebuffer must select and label the highest fully supported lower preset; never claim an effect that was not drawn.

| Tier | Geometry and lighting | Post-processing and visual distinction |
| --- | --- | --- |
| **Low** | Direct 3D drawing; simple low-poly interceptor, flat-color formation silhouettes, 7x5 block shield, sparse star points. One directional diffuse light, ambient fill and depth fog; no offscreen targets or per-pixel multi-light loop. | No post-FX. Bright edge colors and a clean, unobstructed HUD preserve readability. The baseline target is stable 60 Hz on Pi 3 GLES2. |
| **Medium** | Low geometry retained; add emissive bolt cores, 1,000 deterministic star particles maximum, and a single bounded point-light contribution for phase bursts. | Offscreen scene plus quarter-resolution bright-pass / separable blur bloom, contrast grade and subtle vignette. Shield deck stays opaque and non-reflective. Clearly brighter lasers and darker corners distinguish this from Low. |
| **High** | Add a planar mirrored copy of bastion cells, interceptor and formation on the deck; fade reflection by distance and clip below the deck plane. Up to 3 dynamic plasma lights with fixed-radius attenuation. | Half-resolution bloom and planar reflection are both visibly active; crisp reflected silhouettes remain identifiable under bloom. Use a single render target for scene and bounded reflection pass; do not allocate Ultra assets. |
| **Ultra** | Showcase-only multi-part meshes: modeled hull fins, engine nozzles, segmented bastion ribs and articulated leader armor. Fresnel rim/specular shading, per-part emissive materials, soft contact shadows from a low-resolution shadow map or baked soft blob fallback. | High tier's planar reflection plus half-resolution bloom, soft shadowing and a restrained shockwave/radial distortion after beam impacts. No temporal history or nondeterministic render simulation. Must remain optional and display an explicit fallback tier if the target cannot support its passes. |

Keep Low's gameplay silhouettes and collision presentation identical to Ultra; only presentation assets and effects change. Every tier renders the same scene scale and readable attack telegraphs. Cap particle counts, use fixed seeds, and scale effect resolution from screen dimensions with minimum 1x1 targets.

## 4. Sound, Camera Modes & Juice

Use `ferripak::audio::play` with the SDK's procedural sine/noise waveforms. The SDK mixes 48,000 Hz stereo, 800 stereo frames per 60 Hz update, and up to 32 voices; avoid unbounded cue queues and keep sound off the simulation path. Define an original synth palette with modest peak gain and short envelopes:

| Event | Procedural cue |
| --- | --- |
| Menu/start, pause, resume, camera or quality change | Sine 330 -> 660 Hz, 0.06 s, gain 0.07. |
| Primary shot | Sine 720 -> 420 Hz, 0.045 s, gain 0.06. |
| Enemy spawn / dive telegraph | Sine 220 -> 165 Hz, 0.10 s, gain 0.055; a leader telegraph uses the lower dedicated cue below. |
| Enemy hit / kill | Sine 440 -> 880 Hz, 0.075 s, gain 0.08; bulwark kill adds 0.025 s noise at 0.025. |
| Enemy bolt impact / shield-cell damage | Noise 0.035 s, gain 0.055, with a 160 Hz, 0.045 s sine body. |
| Shield-cell break / exposed core | Noise 0.055 s at 0.045 plus a 90 -> 180 Hz, 0.11 s sine. |
| Matching phase absorption | Sine 180 -> 540 Hz, 0.12 s, gain 0.075; charge milestones add three 0.055 s notes at 523/659/784 Hz. |
| Phase switch | Sine 260 -> 390 Hz for Solar; 390 -> 260 Hz for Void, 0.07 s, gain 0.06. |
| Mega-Beam | Sine 90 -> 880 Hz over 0.32 s, gain 0.10, plus 0.04 s noise at 0.025; keep impact transient under 0.8 peak mix. |
| Leader telegraph / armor hit / break | 110 Hz sine, 0.18 s, gain 0.08; armor hit adds 330 Hz, 0.05 s; break adds 660 -> 990 Hz, 0.10 s. |
| Interceptor hit / life lost / game over | 260 -> 130 Hz, 0.22 s, gain 0.09; game over resolves to 110 Hz for 0.20 s. |
| Combo milestone | Three 0.055 s notes at 660/784/988 Hz when the combo reaches each new multiple of 4. |
| Wave/stage clear | Four notes 523/659/784/1047 Hz, each 0.08 s, 3-tick stagger; stage clear adds 130 Hz, 0.18 s. |

Coalesce repeated bolt and shot cues per frame; cap at 2 cues/frame and 24 queued, preserve priority for hit, beam, life and clear events, and rate-limit repetitive impacts. Do not copy any reference game's recognizable melody, sound effect, sample, or voice.

X cycles **Arcade Trench** (fixed overhead/oblique rail view), **Dynamic Chase** (interceptor-following angled view with bounded easing), then **Cockpit** (low near-player view with the horizon fixed and visible projectile telegraphs). Camera is presentation-only; never alter aim, collision or bot inputs. Use fixed `1/60` interpolation steps, clamp camera offsets and reset interpolation after load. Core quality does not select or override camera.

Use brief 4-tick impact hit-stop for a leader armor break, 2 ticks for a normal kill, and 6 ticks for interceptor damage; never stop input sampling or authoritative timers. Camera shake is at most 0.18 world units, decays by `0.82/tick`, and is suppressed in Cockpit or while an eventual reduced-motion preference is enabled. Beam impacts get an expanding ring (24 ticks) and a 6-tick flash, with alpha capped so the HUD remains legible. Combo feedback increments only on consecutive kills within 90 ticks, tops at x5, resets after a miss or interval expiry, and uses short HUD scale/palette pulses rather than blocking text. All juice is deterministic and cosmetic.

## 5. Clean Domain-Driven Module & Test Architecture

Add a new `starfall-bastion` crate to `games/Cargo.toml` and the separate games lockfile workspace. Use `crate-type = ["cdylib", "rlib"]` so cartridge linking and host integration tests share the same library. Keep every `src/**/*.rs` file at or below 450 LOC, aiming for 150-320 LOC. Never create monolithic `gameplay.rs` or `visuals.rs`; do not put `#[cfg(test)]` modules in `src/`.

```text
games/starfall-bastion/
├── Cargo.toml
├── src/
│   ├── lib.rs                    # <= 180 LOC; thin cartridge shell, target-gated imports
│   ├── gameplay/
│   │   ├── mod.rs
│   │   ├── state.rs              # state machine, snapshots and bounded domain types
│   │   ├── entities.rs           # player, formation, shots, bastion and leader
│   │   ├── rules.rs              # tick order, hit resolution, scoring and events
│   │   ├── physics.rs            # rail, formation, dive and collision math
│   │   ├── stages.rs             # deterministic seeded wave definitions
│   │   ├── bot.rs                # fixed-seed attract/QA controller, no rendering imports
│   │   └── save.rs               # fixed 936-byte codec, checksum and validation
│   ├── visuals/
│   │   ├── mod.rs
│   │   ├── arena.rs              # stage scenery, deck and bastion framing
│   │   ├── effects.rs            # cosmetic beam-impact presentation state
│   │   ├── scene.rs              # renderer coordination and target lifecycle
│   │   ├── meshes.rs             # procedural meshes and showcase assembly
│   │   ├── shaders.rs            # bounded GLSL ES 1.00 shader sources
│   │   ├── postfx.rs             # bloom, reflection, grade, shockwave and fallback
│   │   └── hud.rs                # HUD, state overlays and quality/camera labels
│   └── fx_audio/
│       ├── mod.rs
│       ├── synth.rs              # event-to-waveform mapping and voice budget
│       └── camera.rs             # camera modes and deterministic easing
└── tests/
    ├── gameplay_rules.rs
    ├── bot_determinism.rs
    ├── save_roundtrip.rs
    └── audio_camera.rs
```

`src/lib.rs` owns `Game`, SDK button sampling, edge bookkeeping, module wiring, reset/save/load delegation and calls `ferripak::game!(StarfallBastion)` only under `#[cfg(target_arch = "wasm32")]`. Gate raylib dependency/imports and `InitWindow` under `wasm32`; host tests use domain logic and a no-op presentation boundary. `gameplay/` must compile and test without any raylib dependency, import, handle, color, vector, matrix or rendering callback. Exchange plain Rust domain values/events with `visuals/` and `fx_audio/`. Avoid adding the crate's renderer to the main workspace's host `default-members` if doing so would make existing host tests compile a wasm-only renderer.

External tests must cover: movement clamp, shot cadence and shield damage; polarity matching, charge and beam trade; state transitions/pause freeze and wave-clear timing; a seeded bot run repeated for 1,800 ticks yielding identical state/events; exact save bytes roundtrip, checksum/version rejection without mutation, and equal future simulation after restore; audio cue bounds / event mapping; and camera mode cycling, easing clamp and reset behavior. Keep public test surfaces domain-focused; do not test a private shader string by snapshotting it.

## 6. QA Verification Contract

Provide a deterministic attract/autopilot driver in `gameplay/bot.rs` with fixed seed `0x53464233`. It must play the real simulation rather than teleporting entities or mutating scores. The policy prioritizes imminent incoming bolts, moves to the nearest matching-phase interception lane, fires at the nearest exposed attacker, and uses the beam at full charge when at least 3 enemies or a leader cell are aligned. Derive every choice from the current deterministic snapshot; no wall-clock, renderer readback, audio result, or unseeded randomness. Expose a QA-only bot toggle that does not alter production attract behavior or core rules.

The required headless run is **1,800 frames (30 seconds at 60 Hz)** and must demonstrate ongoing play: at least 2 wave/leader events, one player phase change, one matching absorption, at least one beam, and visible outgoing and incoming shots. Record the same bot input trace and outcome across two fresh/reloaded runs; divergence is a failure even if screenshots look similar.

Using `ferripak-headless` / the established headless RetroArch path, capture separate screenshots at frames 300, 600, 1,200 and 1,800 for Low, Medium, High and Ultra (16 images total). Store output outside installed game paths, include selected Core quality in each run, and verify HUD tier labels and four visible tier differences: direct Low, quarter-res bloom Medium, crisp reflection plus half-res bloom High, and multi-part/Fresnel/shadow Ultra. Capture evidence and frame count with QA results; no visible RetroArch launch is required. If a render capability falls back, report the actual tier and treat the requested-tier screenshot as failed rather than silently accepting it.

## Handoff summary

**Planner:** split work across domain rules, codec, bot, visuals, FX audio, packaging and QA using the module map above; preserve all fixed constants and acceptance points.

**Architect:** enforce the 936-byte validated codec, deterministic tick/RNG boundaries, `wasm32`-only raylib coupling, per-file LOC cap and external tests.

**Gameplay / Visual Artist / Sound & FX:** implement the same event contract and specified controls, tier semantics, original assets and procedural cues.

**QA:** run the 1,800-frame deterministic bot contract, compare replays and capture all four tiers independently.

## References

- Nintendo, [Galaga instruction manual](https://www.nintendo.co.jp/clv/manuals/en/pdf/CLV-P-NABNE_en.pdf), gameplay facts for capture/rescue, multi-hit leader and stage progression.
- [StrategyWiki: Galaga/Gameplay](https://strategywiki.org/wiki/Galaga/Gameplay), secondary reference for formation entry, diving attacks and escalating stage structure.
- Repository precedent: `games/snake-fx/src/lib.rs` for SDK quality synchronization and SELECT labeling; `games/prism-breaker/src/lib.rs` for target-gated raylib initialization, domain-driven cartridge shell, edge input, state delegation and button ergonomics; `sdk/src/audio.rs` and `sdk/src/lib.rs` for 60 Hz updates, 48 kHz/800-frame stereo audio, quality enum and input APIs.
