# Tetrad Well 3D: Reverse-Engineering & Architecture Specification

- **Epic:** [#66, Tetrad Well 3D](https://github.com/basiclines/ferripak/issues/66)
- **Daily branch:** `game/tetrad-well`, based directly on `origin/main`
- **Inspiration:** the general falling-block puzzle loop, studied clean-room. All game names, piece silhouettes, well geometry, palettes, UI, sound, and presentation must be original. Do not copy sprites, board layouts, music, dialogue, logos, or trademarks.

## 1. Reference deconstruction and original twist

### What to preserve from the genre

The useful mechanical reference is the legible falling-block loop: read a landing surface, move and orient a descending shape, commit it before the deadline, clear a complete plane, and trade immediate safety for a more valuable setup. Its pacing comes from increasing gravity, time spent planning a landing, and the risk that a small placement error blocks future pieces. The player should always be able to see the active shard, its landing preview, the next shard, the hold slot, the active gravity direction, and the well's remaining headroom.

Historical games use different frame clocks, gravity tables, lock policies, and input-repeat rules; those are not universal genre constants. As a timing reference only, the documented NES implementation runs at approximately 60.0988 Hz and uses 48 frames per row at level 0, then 43, 38, 33, 28, 23, 18, 13, 8, 6, 5, 4, 3, 2, and 1 frame per row from levels 1 through 29+, with plateaus between several levels. Those implementation-specific values are evidence of the classic acceleration curve, not code or tuning to reproduce. See [the documented NES gravity table](https://tetris.fandom.com/wiki/Tetris_(NES,_Nintendo)).

### Tetrad Well's original rules and starting tuning

The playfield is an **8 × 8 × 16 voxel well**. A complete layer is an occupied 8 × 8 plane perpendicular to the current gravity vector. Shards are original four-cell 3D polycubes; do not use a recognizable set of flat seven-piece silhouettes. Select a curated set of at least 12 four-cell shapes with depth offsets, using a deterministic shuffled bag of 12 before repeating. The active shard is shown in a ghost preview at its final resting location.

Use a 60 Hz simulation tick with integer frame counters. These values are the first playable tuning targets, not claims about an original game's exact constants:

| Rule | Starting value |
| --- | --- |
| Normal gravity | One cell every `max(2, 48 - 4 × min(stage, 10))` simulation frames; stage starts at 0 |
| Soft drop (`L`) | One cell every 2 frames; award 1 point per descended cell |
| Hard drop (`R`) | Move directly to the preview and lock immediately; award 2 points per cell |
| Ground lock grace | 30 frames after first grounded contact |
| Lock-reset budget | At most 8 resets from successful lateral moves or piece rotations |
| Horizontal repeat | Move immediately; 10-frame initial delay, then one cell every 2 frames |
| Input buffer | Queue one move/rotate for at most 6 frames before a shard becomes controllable |
| Placement grace | 6 frames of lateral/rotation input after a gravity tick if the shard remains airborne |
| Stage progression | Every 10 cleared layers; gravity increases by 4 frames per row until stage 10, then remains at 8 frames |
| Layer score | `100 × (number of layers cleared)^2 × (stage + 1)` |
| Combo | Add `50 × (stage + 1)` for each consecutive placement that clears at least one layer |
| Shockwave | Y consumes a full 4-charge meter; a layer clear adds 1 charge, a multi-layer clear adds 2, capped at 4 |

These are deterministic design constants. Put them in `gameplay/rules.rs`; represent time as frames, not wall-clock seconds. A failed movement must not reset lock grace. At the reset budget, further movement does not extend the deadline. Scoring, gravity and charge are derived from simulation events, never rendering cadence.

The novel decision is **rotation as a gravity choice**, not a cosmetic view change. `X` rotates the well's local frame by 90 degrees and cycles gravity through four horizontal directions. Existing voxels remain fixed in well coordinates; they settle along the new gravity direction before the next shard is spawned. A shard's local shape and the player's directional inputs are transformed into the new gravity plane. The rotation has a 12-frame cooldown, is unavailable during layer-collapse animation, and may trigger a cascade when newly supported rows become complete. Therefore, a rotation can rescue a crowded landing or complete a plane, but can also make a previously stable stack fall into a worse surface. A clear animation is 18 frames; process the layer removal at its midpoint and resolve settling/cascades before the next shard.

`Y` is a one-shot shockwave available only at full charge. It removes occupied cells in the nearest complete 3 × 3 patch centered on the current landing projection, then settles the remaining cells under current gravity. It cannot remove the active shard, award layer-clear score, or charge itself. It is an emergency route through a lopsided stack, not a way to bypass plane-clearing strategy.

The player balances three risks: delaying a lock for a better fit, spending a gravity rotation that may start a cascade, and saving shockwave charge for a blocked well. A stage palette shift every 10 layers changes presentation only; it must not change hitboxes, contrast needed for piece recognition, or simulation.

## 2. Entities, context, ergonomics and state

### Domain entities and cadence

- **Pilot:** score, best score, stage, combo, charge, active-shard control state, hold-use flag and deterministic RNG state. No narrative dialogue is needed; frame the pilot as a surveyor redirecting unstable mineral growth through a deep geode.
- **Well:** 8 × 8 × 16 occupancy, current gravity orientation, layer-clear state, rotation cooldown and cascade queue. Cells use a compact integer coordinate representation and bounds-checked indexing.
- **Shard:** four distinct local cell coordinates, orientation, current anchor, spawn serial, and collision/landing preview. The next queue is a deterministic 12-entry bag; holding swaps once per placement.
- **Pickups / charge:** no random board pickups. Charge comes from clearing layers, keeping rewards readable and reproducible. The hold slot is the strategic reserve.
- **Hazards:** well overflow is the main hazard. A post-rotation cascade is a hazard as well as an opportunity. If spawn cells overlap settled voxels, transition to GameOver.
- **Waves:** there are no boss encounters; a stage is a 10-layer palette band, not a separate map. On the tenth layer, stop spawning for the clear celebration, update stage and palette, then spawn the next shard. Cascades resolve in deterministic gravity/plane order before stage checks.
- **Attract bot:** run a seeded, bounded planner against the same rules as a player. It may show real placements and clears on the title scene; it must not use a separate simplified renderer or mutate persistent best score.

### State transitions

`Title/Attract -> Playing -> StageClear -> Playing`; `Playing <-> Paused`; `Playing -> GameOver`; `GameOver -> Title/Attract` on confirm or reset.

- **Title/Attract:** show controls, best score, current quality, and a deterministic demonstration after 300 idle frames. Any direction, face-button or Start input begins a fresh run; that initiating input is consumed rather than also moving the first shard.
- **Playing:** accept buffered inputs, tick rules in a fixed order (input, gravity, lock, resolve clear/cascade, score/stage, spawn), then publish an immutable render snapshot.
- **StageClear:** a short overlay/effect over the live well, with no shard input. Continue after the 18-frame clear sequence and all cascades settle.
- **Paused:** entered with Start; freeze simulation, timers, bot and gameplay audio envelopes. Start resumes. Reset returns to Title after confirmation rather than silently discarding the run.
- **GameOver:** freeze the board and show the final score. A new direction/face button or Start returns to Title; the next start begins a new run.

### RetroPad ergonomics

| Input | Action | Ergonomic behavior |
| --- | --- | --- |
| D-pad / left analog stick | Move the shard across its current gravity plane | Normalize analog axes with a 0.35 dead zone; choose the dominant axis; D-pad and stick use the same rules |
| `A` | Rotate shard 90 degrees around its local fall axis | Buffer one rotation for 6 frames; reject a colliding orientation without changing lock time |
| `B` | Hold or swap the next shard | Once per placement; preserve active shard orientation only when the held shard is restored |
| `X` | Rotate well / redirect gravity | Edge-triggered, 12-frame cooldown, unavailable during clear collapse |
| `Y` | Trigger charged shockwave | Edge-triggered; require full charge; explain unavailable state in HUD |
| `L` | Soft drop | Repeat every 2 frames while held |
| `R` | Hard drop | Edge-triggered; lock immediately at landing |
| `START` | Pause/resume; confirm title or game-over | Never repeats while held |
| `SELECT` | Cycle FX quality | Edge-triggered; display the resulting preset; label with `ferripak::set_button_label(0, SELECT, "Cycle FX Quality")` |

Opposing directions cancel. Directional repeats are frame-based and deterministic. Buffer only one move and one rotation; newest input in each category replaces the prior buffered input. A buffered action is discarded after 6 frames or when a state transition makes it invalid. The landing ghost is a non-colliding preview and must remain visible at every tier. Respect reduced-motion behavior: provide a setting or Core Option to suppress shake, camera sweeps and rapid flashes while retaining clear timing and feedback.

### Deterministic save/load envelope

Gameplay has no dependency on raylib or wall time. `save_state` serializes only canonical gameplay state and RNG state; visual particles, camera easing and transient audio are derived/presentation-only and reset on load. Define a versioned little-endian binary format:

| Offset | Size | Field |
| --- | ---: | --- |
| 0 | 4 | Magic bytes `TWD3` |
| 4 | 2 | Schema version, initially `1` |
| 6 | 2 | Header length, initially `20` |
| 8 | 4 | Payload byte length |
| 12 | 4 | CRC-32/ISO-HDLC of payload (reflected polynomial `0xEDB88320`, initial and final XOR `0xFFFFFFFF`) |
| 16 | 4 | Reserved flags, zero in v1 |
| 20 | variable | Payload: state enum, simulation frame, score/best/stage/combo/charge, gravity orientation, occupancy bitset, active/held/queued shard data, lock/gravity/repeat/cooldown counters, clear/cascade queue, input-buffer state, and PRNG seed |

Use explicit field order, fixed-width integers, and bounded counts; never serialize Rust struct memory or pointers. In payload v1, bytes 0–63 are a fixed header: mode and prior mode (`u8` each), gravity and flags (`u8` each), simulation frame (`u64`), score and best (`u64` each), stage and combo (`u16` each), charge (`u8`), gravity counter (`u16`), lock frames/reset count and X/Z repeat counters (`u8` each), rotation cooldown and clear timer/layer count (`u8` each), bag cursor (`u8`), buffered move/rotation/age and held-input bits (`i8`, `i8`, `u8`, `u16`), gameplay and bot RNG states (`u32` each), then zero-filled reserved bytes through offset 63. Mode values are Title=0, Playing=1, StageClear=2, Paused=3, GameOver=4; gravity values are +X=0, +Z=1, -X=2, -Z=3. Flag bit 0 means hold-used and bit 1 means bot-active; all other flag bits are zero. Held-input bits 0–3 are -u, +u, -v, +v; 4 is soft drop; 5 hard drop; 6 rotate shard; 7 hold; 8 rotate gravity; 9 shockwave; 10 Start; 11 Select; bits 12–15 are zero. Buffered move/rotation value -1 means none; directions and rotations use 0–3. Unknown bits and invalid enum values are rejected. Bytes 64–191 are the 1,024-cell occupancy bitset in z-major, then y, then x order, least-significant bit first. Bytes 192–207 are the active shard (four local signed xyz offsets, signed xyz anchor, orientation 0–3); 208–223 are the optional held shard in the same encoding, with a sentinel orientation for empty; 224–415 are 12 fixed 16-byte bag entries (four signed xyz offsets, orientation, family ID, valid flag, one reserved zero byte). Shard cell offsets are defined in the local fall plane; the gravity-axis coordinate is zero before transformation. The initial v1 payload is exactly 416 bytes; reserved bytes and fields must be validated as zero/sentinel as specified.

Set the v1 payload maximum to **4,096 bytes** and `STATE_CAPACITY` to at least **4,116 bytes** including the 20-byte header. Validate magic, version, lengths, checksum, enum values, coordinate bounds, queue sizes and board consistency before mutating live state. Reject unknown versions and truncated/corrupt states without partial application. A save/load round trip followed by identical input must produce identical state and score.

## 3. Graphics quality tiers

Initialize from `ferripak::quality()` (`Quality::Low | Medium | High | Ultra`) and map it to the active preset. If the Core reports no explicit quality, default to High. Poll quality changes and adopt a changed Core setting; `SELECT` cycles the local preset in the same Low → Medium → High → Ultra → Low order, matching Snake 3D FX. Keep the preset label and visible treatment synchronized. Set the button label exactly to **Cycle FX Quality**. Do not assume changing this in-game cycle writes a Core Option.

Share one canonical scene and gameplay snapshot across tiers. Geometry, collision and score do not vary with quality. Use reusable cube/beveled-polyhedron meshes, a fixed orthographic or perspective projection per camera mode, and a restrained mineral palette with high-contrast active/ghost shards. All shaders must have a GLES2 `#version 100` implementation and a GL33-compatible variant, using `attribute`/`varying`, `texture2D`, `gl_FragColor`, explicit precision guards as appropriate, and no compute shaders, SSBOs, geometry shaders, or mandatory floating-point render targets.

| Tier | Concrete render budget and appearance |
| --- | --- |
| **Low** | Reuse one low-poly block mesh (cube with a narrow bevel), simple vertex lighting plus a single directional diffuse term, opaque faceted well and crisp ghost shard. Present a full-resolution scene target without grading, bloom or reflections; draw directly only if target allocation fails. Draw a small fixed number of well-edge highlights. This is the readable Pi baseline. |
| **Medium** | Same gameplay meshes with visibly brighter emissive shard edges and animated layer-clear pulse. Render scene at full size; bright-pass and two-pass separable bloom at quarter resolution, plus a subtle palette grade/vignette. Floor stays opaque and non-reflective. |
| **High** | Add clearly visible planar reflection of settled shards, active shard and well rails on the floor, clipped/faded by a translucent floor mask. Use a half-resolution reflection target and half-resolution bloom; shift one arena key light with each gravity orientation and apply the stage palette grade. Reflection is distinct from a darker floor tint and must be absent in Medium. |
| **Ultra** | Use multi-part showcase meshes for the well, shard cores, bevels and crystal facets; Fresnel rim shading on translucent shard shells, emissive subsurface-style inner glow, multi-part moving key/rim lights, soft contact shadows and blurred planar reflections. Add an angled/orbital showcase camera with bounded motion and full/half-resolution targets only where supported. Fall back explicitly to High when a required target/shader fails; show the actual active tier in HUD. |

Render targets must be recreated on resolution changes and released when replaced. Clamp target dimensions to at least 1 × 1. Avoid unbounded particle lists; cap the clear/shockwave burst budget (for example 96 particles) and update visual randomness from an independent seeded stream. Measure the 4-tier visual check on the headless harness at Low, Medium, High and Ultra. Ultra is a desktop showcase, not a Pi 3 performance promise. Linux ARM64 is the established target; Apple Silicon remains experimental, so shader portability in source is not proof of full frontend parity.

## 4. Sound, cameras and juice

Generate 48 kHz stereo samples procedurally and submit bounded buffers through `ferripak::audio::play`. Keep synthesis deterministic, allocation-bounded and independent of graphics quality. Provide a master limiter/soft clipper and short fades to prevent clicks. Use no borrowed soundtrack, sampled voice, or external copyrighted audio.

| Event | Synth cue |
| --- | --- |
| Menu move / confirm | Short sine blip, 440–660 Hz, 25–45 ms |
| Shard lateral move / shard rotate | Quiet 90–140 ms triangle/sine tick, pitch varies with direction/orientation |
| Hold / swap | Two-note 180–260 ms arpeggio with a soft noise transient |
| Soft drop / hard drop | Filtered noise tick for soft drop; 70–110 ms descending sine + noise impact for hard drop |
| Lock | 35–60 ms low sine/thump with restrained high click |
| Gravity rotation | 220–360 ms stereo-panned rising/falling tone, pan follows the new direction |
| Layer clear | 250–450 ms ascending chord; add one short partial per extra layer, bounded to 4 |
| Cascade | 100–180 ms descending resonant tone per cascade, with decreasing gain |
| Shockwave | 300–500 ms low-to-high sweep plus a brief filtered-noise burst |
| Charge ready | 120–180 ms two-note confirmation, played once at full charge |
| Stage clear / palette shift | 500–800 ms original five-note synthetic motif, no melody borrowed from the inspiration |
| Game over | 450–700 ms descending three-tone release |
| Attract transition | Quiet 250–400 ms ambient chord, sparse and safely interruptible |

Avoid overlapping more than 8 gameplay voices; coalesce repeated movement ticks and prioritize clear, rotation, shockwave and game-over events. Pause suspends cue scheduling. Save/load does not replay prior events. Provide a mute/volume path if exposed by the SDK and never let audio buffer length affect simulation.

Provide two explicit camera modes: **Arcade** is stable overhead/oblique with the entire well in frame and gravity shown by a clear directional marker; **Showcase** is a restrained angled/orbital view that eases toward the active face while keeping the ghost and well opening visible. Do not rotate the camera just because gravity changed in Arcade mode. In Showcase, animate over at least 18 frames, not an instantaneous snap. A single dedicated input or title option can switch modes; document its final binding before implementation and do not steal `X`, `Y`, `SELECT` or `START`.

Use 2–3 frames of hit-stop only on hard drop, multi-layer clear and shockwave; never halt input long enough to make control feel lost. Impact shake should decay over 8–12 frames, be directionally aligned with the impact, and be disabled in reduced-motion mode. Combo feedback escalates in scale/color/voice with a strict cap so the playfield stays readable. Layer removals, cascades and shockwave use distinct rings/particles; clamp flashes and never flash the full screen white.

## 5. Clean domain-driven module and test architecture

Keep all Rust files at **450 LOC maximum**, targeting 150–320 LOC. Split by domain responsibility rather than allowing `gameplay.rs` or `visuals.rs` to become monoliths. No inline `#[cfg(test)]` blocks in `src/**/*.rs`.

```text
games/tetrad-well/
├── Cargo.toml                         # crate-type = ["cdylib", "rlib"]
├── src/
│   ├── lib.rs                          # thin cartridge shell, <= 180 LOC
│   ├── gameplay/
│   │   ├── mod.rs
│   │   ├── state.rs                   # state machine and fixed-tick orchestration
│   │   ├── entities.rs                # board, shard, pilot and value types
│   │   ├── rules.rs                   # movement, gravity, scoring, collision, clears
│   │   ├── physics.rs                 # deterministic settling and gravity transforms
│   │   ├── stages.rs                  # stage cadence, palettes as IDs, spawn bag
│   │   ├── bot.rs                     # seeded attract/autopilot planner
│   │   └── save.rs                    # versioned codec and validation
│   ├── visuals/
│   │   ├── mod.rs
│   │   ├── scene.rs                   # raylib scene orchestration
│   │   ├── meshes.rs                  # well and showcase mesh construction
│   │   ├── shaders.rs                 # GLES2 / GL33-compatible shader sources
│   │   ├── postfx.rs                  # targets, bloom, reflection, fallbacks
│   │   └── hud.rs                     # HUD and control prompts
│   └── fx_audio/
│       ├── mod.rs
│       ├── synth.rs                   # pure event-to-sample synthesis
│       └── camera.rs                  # camera modes and presentation easing
└── tests/
    ├── gameplay_rules.rs
    ├── bot_determinism.rs
    ├── save_roundtrip.rs
    └── audio_camera.rs
```

`src/lib.rs` owns the `ferripak::Game` adapter, input edge detection, host callbacks and calls to `ferripak::game!(Game)` behind `#[cfg(target_arch = "wasm32")]`. It samples `ferripak::quality()`, labels SELECT with `ferripak::set_button_label(0, SELECT, "Cycle FX Quality")`, asks gameplay for an immutable render snapshot, and passes it to visuals/audio. Keep it at or below 180 LOC.

`gameplay/` must compile and test without importing `raylib`, textures, shaders, `Camera3D`, or rendering callbacks. It owns fixed-step state, RNG, rules, bot decisions and serialization. `visuals/` owns all raylib coupling and turns snapshots into draw calls. `fx_audio/synth.rs` should expose a pure event-to-sample function; only the outer adapter schedules the resulting buffer with `ferripak::audio::play`. Keep effect settings outside simulation state except for explicitly serialized user/gameplay settings.

Put behavior tests only under `tests/`: movement/collision/gravity/line-clear/cascade and lock timing in `gameplay_rules.rs`; same seed and input trace produce byte-identical bot action traces in `bot_determinism.rs`; valid/corrupt/version-mismatch state behavior in `save_roundtrip.rs`; event sample bounds, deterministic cue output and camera transition/reduced-motion behavior in `audio_camera.rs`. Do not test GPU output in unit tests; cover rendering with headless screenshots.

## 6. QA verification contract

Provide an attract/autopilot driver that feeds the ordinary gameplay input/rules path with a fixed seed and no wall-clock reads. It must produce **1,800 simulation frames (30 seconds at 60 Hz) of active gameplay** with visible movement, locks, gravity rotations, several clears/cascades, stage palette shifts when reached, audio events and an eventual recoverable state. A title idle loop alone does not satisfy this contract. The bot must not bypass collision, scoring or state transitions.

Automated verification for Planner, Architect and QA:

1. Run game-workspace formatting, `cargo test -p tetrad-well`, and the wasm32 release build from `games/`. Ensure integration tests compile against the `rlib` target while packaging consumes `cdylib`.
2. With the built cartridge and headless harness, run the deterministic 1,800-frame bot trace twice from the same seed. Compare event/action trace hashes, scores, clear counts, and final serialized gameplay state; all must match.
3. Capture **separate** headless screenshots at Low, Medium, High and Ultra using the harness's quality option (the existing Core option compatibility key is `rustro_quality`). Verify the HUD reports the selected tier, the ghost remains visible, and the visual differences match Section 3. At minimum include an opening active frame, a clear/cascade frame, and a stage-palette frame when reached.
4. Exercise simultaneous D-pad and analog movement, edge-triggered actions, 6-frame buffering, lock-reset cap, pause/resume, reset, hold-once-per-piece, charge bounds, overfill, malformed saves, old/unknown save versions, resolution change, and unavailable Ultra render targets.
5. Confirm no `raylib` dependency in gameplay modules, no inline source tests, no `src/**/*.rs` file above 450 LOC, no copied assets, and no visible RetroArch launch as part of routine visual checking.

Linux ARM64 is the established Ferripak target. Use Pi-tuned settings and treat every performance claim as unmeasured until captured there. macOS Apple Silicon remains experimental; successful GLES2-source compilation or a desktop headless screenshot does not establish Metal/Vulkan frontend parity.

## Handoff

**Planner:** turn the constants and controls above into one scoped playable milestone and preserve gameplay/rendering/audio boundaries. **Architect:** implement the crate/module skeleton and deterministic state/save types before renderer integration. **Gameplay:** prioritize fixed-tick rules, rotations, settling, clears, scoring and the bot. **Visual Artist:** implement readable Low first, then each visibly distinct tier and fallback. **Sound & FX:** implement bounded event synthesis and reduced-motion-safe effects. **QA:** use the deterministic 1,800-frame contract and four independent screenshots; report actual supported platforms and any unmet rendering target.
