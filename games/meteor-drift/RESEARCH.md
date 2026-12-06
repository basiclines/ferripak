# Meteor Drift 3D - Research & Architecture Specification

**Epic:** #54, “Meteor Drift 3D” (2026-12-06)

**Branch:** `game/meteor-drift`, based directly on `origin/main`

**Stage:** Research handoff for Planner and Architect

**Reference:** clean-room adaptation of the 360-degree inertia, wraparound arena, firing, and asteroid-splitting loop popularized by *Asteroids*. This is a mechanics study, not a reconstruction of its source, art, sound, levels, or branded presentation.

## 1. Reference deconstruction and original twist

### What makes the reference loop work

The classic loop makes the player steer a fragile ship in a continuous field, not point a turret at a fixed target. Rotation, thrust, and inertia are separate actions; momentum persists after thrust stops, and the screen wraps so a retreat can become an attack. A shot can solve the immediate threat while splitting a large target into several smaller, faster threats. Smaller targets are harder to hit and carry more value. The player therefore weighs firing lanes, velocity, turning time, proximity, and short-term safety against a longer-term wave clear. A cleared field offers a brief breath before the next wave.

The familiar reference does not prescribe one universal numeric simulation: arcade revisions and later ports differ. Do not copy a ROM-specific tuning table. The following are the exact, fixed-step **Meteor Drift** targets; they preserve the readable inertia-and-splitting rhythm while defining a testable game of its own.

### Simulation contract (60 ticks per second)

All rules use an integer 60 Hz simulation tick. Rendering may interpolate but never advances gameplay. Positions wrap on a torus; collision checks use the nearest wrapped image. Angles are radians, zero points right, positive turns counter-clockwise. Use a seeded xorshift32 PRNG; never seed from wall-clock time.

| Rule | Initial target |
| --- | --- |
| Arena | 36 x 20 world units; wrap at each edge. Start safe radius 13.5 units. |
| Ship | Radius 0.42; turn 240 degrees/s (4 degrees/tick); thrust 0.075 units/tick²; speed cap 0.24 units/tick. |
| Drift | Multiply velocity by 0.998 per tick; brake multiplies by 0.94 per tick, with no direction snap. |
| Fire | One pulse every 9 ticks; 12 live player pulses maximum; muzzle speed 0.42 units/tick plus ship velocity; lifetime 78 ticks; radius 0.10. |
| Rocks | Wave 1 starts with four large rocks; wave `w` starts with `min(4 + floor((w-1)/2), 9)` large rocks. Large/medium/small radii are 1.35/0.82/0.48; their speed ranges are 0.035-0.055/0.050-0.075/0.070-0.100 units/tick. |
| Split | Large -> two medium -> two small per medium. Children inherit the parent direction with deterministic ±35-degree spread and receive 0.018 units/tick outward impulse. Small rocks do not split. |
| Scoring | Large/medium/small: 20/50/100 points. A split-core shot chain adds 25 per chained hit, capped at +100 per hit. |
| Lives / grace | Three lives. Respawn at arena center after 60 ticks; 120 ticks collision grace, with a visible blink at 8 Hz. No death during the opening 90 ticks. |
| Wave pacing | New wave appears 90 ticks after all rocks and active cores are gone. Arena warning begins with 600 ticks remaining; radius contracts linearly from 13.5 to 8.0 over the next 600 ticks. At the final radius, contact with the boundary costs one life; the arena never becomes smaller than 8.0. |
| Core | Each large or medium split exposes a core at the split point for 150 ticks, maximum 32 active cores. A core attracts nearby player pulses within 4.5 units by at most 12 degrees/tick toward itself; it bends rather than teleports shots. |
| Burst | X consumes 100 charge (0-100). A burst creates a 3.0-unit field for 45 ticks; shots in it curve up to 24 degrees/tick toward the nearest core. A hit made while a pulse has been bent earns the chain bonus. |

`StageClear` freezes the simulation for its 90-tick inter-wave beat; the contraction clock is per wave and resets to 1,200 ticks. A run ends on zero lives. The game has no forced hyperspace/teleport, fixed-screen formations, recognizable saucer, or copied score typography. The fresh tactical question is whether to leave a core alive as a controllable bank-shot anchor or shoot it to remove a hazard and risk losing the chain window while the arena shrinks.

**Copyright boundary:** create original ship, rock, core and HUD silhouettes, palettes, names, procedural geometry, and synthesized audio. Do not use source-game sprites, vector paths, wave layouts, sound samples, dialogue, logos, cabinet typography, or trademarks. Spawn positions and rock headings come only from the game seed and rules above; no authored reproduction of a classic stage.

## 2. Entities, context, ergonomics and persistence

### Fiction and game objects

The player pilots a survey skiff inside a failing orbital salvage field. The brief premise is delivered through the title card and HUD; no dialogue or licensed setting is required.

- **Pilot skiff:** position, velocity, facing, fire cooldown, lives, collision grace and burst charge.
- **Fracture rocks:** three radii, spin, stable entity ID and deterministic child split. Collision with the skiff costs a life; a pulse destroys a rock.
- **Gravity cores:** short-lived anchors revealed by large/medium fractures. They curve pulses and supply burst charge when collected by the skiff (25 charge each).
- **Pulses:** capped player projectiles whose age, lifetime, velocity and bent status are simulated.
- **Arena / wave director:** contraction timer, current radius, wave number and spawn stream. There is no live enemy boss in the approved concept; every third wave ends with a **Core Surge**: one large rock with 1.5x health represented by two hits, plus a denser core field. It uses the same rock silhouette and collision rules, not a new boss subsystem.
- **Feedback only:** sparks, glow, shake and audio are derived presentation, never collision entities.

### State and input

States are `Title/Attract -> Playing -> StageClear -> Playing`, with `Paused` resuming its exact previous state and `GameOver` returning to Title on confirm. Title attract runs the deterministic bot described in QA; any gameplay input leaves attract. Start pauses/unpauses; Start or A confirms the title and restarts after GameOver. Reset initializes a new run from the fixed opening seed.

| RetroPad | Action and ergonomics |
| --- | --- |
| D-pad / left analog stick | Rotate left/right and thrust up. Digital and analog map to the same three intents; analog uses a 0.25 dead zone and scales turn/thrust from 0.25-1.0. |
| A / R | Fire a pulse (same action, edge-triggered/repeat by cooldown). |
| B / L | Brake/stabilize drift (same action, held). |
| X | Spend a full burst charge; one activation per press. |
| Y | Toggle arcade overhead and angled chase camera. |
| Start | Pause / resume; confirms Title and GameOver. |
| Select | Cycle FX quality Low -> Medium -> High -> Ultra -> Low; label port 0 with `ferripak::set_button_label(0, ferripak::button::SELECT, "Cycle FX Quality")`. |

On Title, A or Start begins; B returns from the attract high-score panel. During play, the ship remains centered only in arcade camera mode; chase framing follows with a capped 20% position offset so edge threats remain visible. Show the current camera and FX preset without hiding the arena radius warning.

Button edges are sampled once per simulation tick. Fire buffers for 6 ticks while the cooldown is active; a buffered pulse fires on the first available tick. Burst buffers for 8 ticks only when charge reaches 100; it is discarded after expiry, never fires twice from a held button, and does not activate while paused. A fresh press after unpause is required for burst. Pause and resume take effect on the next tick. Collision grace is exactly the 120-tick respawn window above. The bot uses these same intents and buffering rules.

### Deterministic save format

Implement `save_state` / `load_state` in gameplay, independent of graphics handles. Little-endian, versioned bytes; `STATE_CAPACITY = 2560`. Reject unknown magic/version, incorrect length or checksum, counts over their pool limits, non-finite floats, invalid enum values, and truncated data without partially changing the live game.

| Offset | Bytes | Contents |
| --- | ---: | --- |
| 0 | 4 | ASCII `MDR3` magic |
| 4 | 2 | Format version (`1`) |
| 6 | 2 | Payload length, maximum 2,364 |
| 8 | 4 | CRC-32/ISO-HDLC of payload bytes only |
| 12 | 4 | Simulation tick, u32 |
| 16 | 4 | xorshift32 state (zero is invalid) |
| 20 | 16 | Session: state u8, wave u8, lives u8, camera u8, score u32, combo u16, burst charge u16, arena radius in 1/256 units u16, contraction ticks u16 |
| 36 | 24 | Pilot: x/y/vx/vy/facing as five IEEE-754 f32 values, grace ticks u16, fire cooldown u16, pending-input bits u16, reserved zero u16 |
| 60 | 4 | Rock count u8, core count u8, pulse count u8, reserved zero u8 |
| 64 | 28 each | Up to 56 rocks, in ascending stable-ID order: x/y/vx/vy/angle/spin f32 (24 bytes), size u8, hit points u8, stable ID u16 |
| after rocks | 16 each | Up to 32 cores, ascending stable-ID order: x/y f32, life ticks u16, strength u16, stable ID u16, flags u16 |
| after cores | 20 each | Up to 12 pulses, ascending stable-ID order: x/y/vx/vy f32, age ticks u16, lifetime ticks u16 |

Payload length is exactly `44 + 28*rocks + 16*cores + 20*pulses`; header plus maximum payload is 2,384 bytes. Remaining capacity is reserved and must be zero. Save all simulation state and pending buffered inputs; do not save render targets, particles, audio voices, camera shake, or the selected Core quality. On load, clear transient presentation/audio and rebuild visuals from the restored state. `load_state` validates into a temporary state before swapping it in. Stable ordering and PRNG state must make the next 1,800 ticks byte-for-byte repeatable.

## 3. Graphics quality tiers

At startup and whenever the Core quality changes, read `ferripak::quality()` and map `Quality::Low|Medium|High|Ultra` to the matching preset. If `quality()` returns `None`, begin at Medium. A rising Select edge cycles a local preset; display it immediately. On a subsequent Core quality change, the Core value wins and resynchronizes the cycle. Set the Select label exactly as listed above. Apply tier changes at a frame boundary; resize/recreate render targets safely.

Target the existing raylib game renderer and GLES2 first. Keep common shader behavior in paired, semantically equivalent GLSL ES `#version 100` and desktop GL 3.3 variants where the active renderer requires it. Use GLES2-safe attributes/varyings, `texture2D`, bounded loops and no geometry/tessellation shaders; desktop variants use matching uniforms and equations. Do not claim one `#version 100` source is directly valid as GL 3.3 core.

| Tier | Geometry and lighting | Post-FX and visible difference |
| --- | --- | --- |
| **Low** | One low-poly skiff (<= 24 triangles), icosahedral rocks (<= 20 triangles each), faceted core octahedra; one directional light plus ambient term; flat-color boundary grid. Small fixed spark budget (32). | Direct scene, no render-target effects, no reflection or bloom. Silhouettes, pulse paths, and danger ring stay crisp at the lowest GPU cost. |
| **Medium** | Low-tier meshes with 2-step rock facets, emissive core facets, soft nebula backdrop and short pulse trails; one directional plus core point-light approximation. Spark budget 64. | Quarter-resolution bright-pass + two-pass separable bloom and a restrained vignette. No planar reflection. Clearly visible glow halo and fog establish a distinct middle preset. |
| **High** | Medium meshes plus beveled procedural fracture seams, layered core geometry and up to four nearest-core point lights; one diffuse/specular key light. Spark budget 96. | Half-resolution bloom and a planar floor/arena reflection of skiff, rocks and cores at 0.25 opacity with fade by distance; reflection is visibly distinct from Medium. GLES2 uses bounded draw passes and no framebuffer feedback. |
| **Ultra** | Showcase skiff from multiple original parts (hull, fins, canopy, engine), three-part fractured rocks with inner facets, layered gravity cores, instanced-looking dust assembled from bounded batches. Fresnel rim shading on cores and hull; soft contact-shadow blobs under nearby objects. Spark budget 160. | Half-resolution bloom, soft-shadow pass, vignette and lens glow; showcase camera can ease into chase framing but never occludes threats. Richer geometry and Fresnel highlights distinguish Ultra even if an optional effect cannot allocate. Degrade effect-by-effect to High and identify any unavailable effect on the HUD; do not silently advertise unavailable Ultra effects. |

All palettes are original and high-contrast: player/pulses separate from rocks, cores are the only high-saturation gravity color, and danger-ring contrast rises during the 600-tick warning. Keep shader arithmetic bounded and precision-safe on GLES2. The shader changes only lighting/presentation; CPU gameplay and save bytes are identical across tiers.

## 4. Sound, camera and juice

Generate procedural 48 kHz stereo samples and submit through `ferripak::audio::play`; no recorded samples. Use short, bounded voices with deterministic phase/envelope and a fixed voice-stealing policy (oldest low-priority voice first). Pan from world x relative to the ship; clamp stereo gains to [0,1]. Events:

| Event | Synth cue |
| --- | --- |
| Thrust / brake start | Filtered noise burst, 90 ms / 55 ms; loop only while held, release over 40 ms. |
| Pulse fired | Sine 880 -> 420 Hz, 65 ms, 8 ms attack / exponential decay. |
| Large / medium / small fracture | Triangle 220 / 440 / 660 Hz, 110 ms; add a 20 ms noise crack. |
| Core exposed / collected | Sine 660 -> 1,320 Hz, 180 ms / 120 ms with a soft second harmonic. |
| Pulse bends / chain bonus | Short stereo sine chirp 520 -> 1,040 Hz, 75 ms; raise pitch by 5% per chain, cap at 25%. |
| Burst armed / spent | Rising 160 -> 640 Hz, 150 ms / descending 640 -> 90 Hz, 240 ms plus low noise. |
| Ship hit / respawn | Low 110 Hz impact plus 45 ms noise / 330-660-990 Hz three-note, 300 ms sequence. |
| Arena warning / contraction | 660 Hz pulse every 60 ticks during warning; low 55 Hz 250 ms down-sweep at contraction start. |
| Stage clear / Core Surge / game over | Original three-note ascending 392/523/784 Hz, 360 ms / two-note 196/294 Hz, 240 ms / descending 440->110 Hz, 500 ms. |

Use the **Arcade Overhead** camera as the precise default: stable plane, small capped follow, whole active arena visible. **Angled Showcase** pitches 18 degrees, eases 0.35 seconds between modes, follows the ship with a 0.12 follow factor, and applies no gameplay-dependent zoom. Low tiers keep it fixed; High/Ultra may use subtle motion. Shake is deterministic presentation feedback: hit strength 0.18 world units for 8 ticks, large fracture 0.08 for 4 ticks, burst 0.05 for 3 ticks; cap total at 0.22. Add 3 ticks hit-stop on ship hit and 1 tick on large fracture, without skipping input or altering the simulation clock. Provide a reduced-motion flag in `fx_audio::camera` that zeros shake and eases, retaining all state and audio cues. Combo feedback increments only on consecutive bent-pulse hits; show a concise `CHAIN xN` tick and rising pitch, clear after 90 ticks without a chained hit.

## 5. Domain-driven module and test architecture

Keep the game cartridge modular; **do not create monolithic `gameplay.rs` or `visuals.rs` files**. `src/gameplay/` is pure Rust rules/state/save/bot code with no `raylib` imports or handles. Visual and SDK boundaries live in the thin cartridge shell and `visuals` / `fx_audio`. Each `src/**/*.rs` file must remain <= 450 LOC; target 150-320 LOC and split by domain when it approaches the ceiling. No inline `#[cfg(test)]` blocks in `src/**/*.rs`.

```text
games/meteor-drift/
├── Cargo.toml                     # [lib] crate-type = ["cdylib", "rlib"]
├── RESEARCH.md
├── src/
│   ├── lib.rs                     # <= 180 LOC; SDK cartridge shell
│   ├── gameplay/
│   │   ├── mod.rs
│   │   ├── state.rs               # state machine, input intents, tick ownership
│   │   ├── entities.rs            # plain data types and stable IDs
│   │   ├── rules.rs               # movement, collisions, scoring, split/core rules
│   │   ├── stages.rs              # waves, contraction and cadence
│   │   ├── bot.rs                 # deterministic attract/autopilot driver
│   │   └── save.rs                # validated versioned byte layout
│   ├── visuals/
│   │   ├── mod.rs
│   │   ├── scene.rs               # camera-independent scene orchestration
│   │   ├── meshes.rs              # procedural game meshes
│   │   ├── shaders.rs             # paired GLES2 / GL33 shader sources
│   │   ├── postfx.rs              # tier targets, bloom, reflection, fallback
│   │   └── hud.rs                  # state, quality, chain, danger, score
│   └── fx_audio/
│       ├── mod.rs
│       ├── synth.rs               # event-to-voice synthesis and mix
│       └── camera.rs              # camera modes, shake and reduced motion
└── tests/
    ├── gameplay_rules.rs
    ├── bot_determinism.rs
    ├── save_roundtrip.rs
    └── audio_camera.rs
```

`lib.rs` declares `#[cfg(target_arch = "wasm32")] ferripak::game!(Game);`, adapts SDK input to pure gameplay intents, calls the deterministic tick, then asks visuals/audio to present emitted events. It handles `start`, `update`, `reset`, `save_state`, and `load_state`; visuals are reconstructed after reset/load. Gameplay exposes value snapshots/events rather than renderer objects. Tests compile as integration tests against the `rlib`; the `cdylib` remains the cartridge.

## 6. QA verification contract

`gameplay::bot` must produce a seeded, repeatable stream of normal gameplay intents without wall clock, display, random host input, or renderer dependency. The title attract mode and a test driver use the same bot and rules. For headless RetroArch / `ferripak-headless`, drive at least 1,800 simulation frames (30 seconds at 60 Hz), with scripted seeded variation so footage contains thrust, shots, fractures, core bends, a burst, a wave transition and visible contraction warning. If a single fixed seed does not reach each event, use a small documented seed set and concatenate/reset runs while preserving deterministic replay.

Capture four separated screenshots from active gameplay, one each at `Low`, `Medium`, `High`, and `Ultra`, using the harness preset option when available or the Select cycle. Keep framing and scripted inputs identical; record the chosen seed, frame number, resolution, quality and artifact path. Inspect the images for readable gameplay and meaningful tier differences, especially no reflection at Low/Medium, planar reflections at High, and multi-part geometry/Fresnel/shadows at Ultra. A missing optional post-FX allocation must be reported in the HUD and evidence, not counted as a successful Ultra capture.

Required automated checks:

- Fixed-step rules: wraparound, thrust/braking caps, cooldown/buffer expiry, grace frames, split counts, scoring, core bend and arena warning/contraction.
- Bot determinism: equal seed + equal tick count yields identical intents, state and save bytes; distinct seed changes at least one decision sequence.
- Save roundtrip: initial, active mixed-entity, wave transition and maximum-pool states; reject bad header/checksum/counts/non-finite values without mutation; resumed ticks match uninterrupted ticks.
- Audio/camera: each event emits bounded stereo samples at 48 kHz; voice limits/stealing stable; camera toggles ease, shake caps, reduced motion removes camera movement only.
- Headless: 1,800-frame run produces meaningful active-play output and four independent tier screenshots without launching visible RetroArch.

## Handoff checklist

- Planner: preserve the approved premise, fixed-step constants, control contract, three-section module boundaries and QA evidence.
- Architect: keep gameplay renderer-free, each Rust source file within its LOC cap, versioned save data validated before mutation, and four quality presets behaviorally distinct.
- Do not add platform parity claims beyond the tested build. Raspberry Pi Linux ARM64 is implemented; macOS Apple Silicon remains experimental, with Snake 3D FX as the first proven Vulkan/Metal bytecode example.
