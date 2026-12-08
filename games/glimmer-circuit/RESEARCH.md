# Glimmer Circuit 3D: Reverse-Engineering & Architecture Specification

**Issue:** #88, approved 2026-12-08

**Branch:** `game/glimmer-circuit`, based on `origin/main`
**Design premise:** Clean-room 3D maze chase in an original moonlit glasshouse. Guide a lantern moth through dew-lit paths while dusk sprites hunt; spend gathered light to lay temporary ribbons that lure the sprites and charge phase gates.

This is a handoff specification, not an implementation or a claim of platform parity. The classic reference below is analyzed for pacing and mechanical principles only. Do not reuse its maze, characters, names, art, dialogue, sound, or source code.

## 1. Reference Deconstruction & Original Twist

### Classic loop and measurable reference

The mechanical reference is the 1980 arcade maze-chase game commonly known as Pac-Man. Its risk/reward rhythm comes from routing through a maze to collect many small objectives while faster pursuers close in; a scarce, temporary power-up briefly reverses that relationship. Junction choice, route commitment, and timing matter more than combat. Difficulty rises by changing relative movement rates and shortening safe windows.

Use the following documented first-board/early-board values as comparative reference points, not as implementation requirements:

| Reference behavior | Documented value |
| --- | --- |
| Simulation cadence | 60 frames/second |
| Player speed | 80% of maximum on level 1; 90% on levels 2-4; 100% on levels 5-20; 90% from level 21 onward |
| Ordinary collectible movement pause | 1 frame per dot |
| Power-up movement pause | 3 frames |
| Level-1 frightened window | 6 seconds (360 frames), followed by 5 warning flashes |
| First-level pursuer mode cadence | Scatter 7 s, chase 20 s, scatter 7 s, chase 20 s, scatter 5 s, chase 20 s, scatter 5 s, then chase |
| Tunnel risk/reward | Pursuers slow to nearly half speed while traversing the side tunnel |

These constants make a useful study of acceleration across levels, short tactical reversals, warning readability, and the way a safe route can become dangerous after a temporary advantage expires. A regular pickup's one-frame stop and a power-up's three-frame stop are also part of the original risk budget: collecting is not free. The first-level six-second power window gives a player a finite interval to convert a defensive pickup into several offensive encounters.

Reference sources:
- [The Pac-Man Dossier](https://phil.rodgers.ai/pacmandossier/) for movement, dot pauses, speed progression, mode cadence, and tunnel behavior.
- [Pac-Man Power Pellets Explained](https://mrpacman.com/pacman-power-pellets/) for frightened-mode duration, flashing warning, and level progression.

### Glimmer Circuit's original rules

Retain the broad collect-route-evade rhythm, but replace the stationary maze-clear/power-pellet loop with a spatial light economy. Every board is generated from a Glimmer-specific seeded layout; never trace or adapt a classic board.

| Rule | Exact proposal |
| --- | --- |
| Board | 23 columns by 21 rows, integer tile coordinates, 1 world unit per tile; border cells are walls. Generate from a seeded 11-by-10 logical lattice, expand corridors, then add seeded loops. Validate connectivity between spawn, each wave's 12 dew-lights, its gate, and the exit before play. |
| Run clock | Fixed 60 Hz simulation; one update is one deterministic tick. Rendering frame rate and FX tier never change gameplay time. |
| Player movement | Position is an integer in 1/6000-tile units. Stage 1 speed is 3.0 tiles/s (300 units/tick), rising by exactly 0.1 tiles/s per stage to a 4.0 tiles/s cap at stage 11. Cardinal movement only; stop at walls and snap to a junction within 480 units (0.08 tile). |
| Pursuer movement | Two dusk sprites in stage 1; add one on each even-numbered stage, up to four. Base speed is 2.4 tiles/s, rising by 0.08 tiles/s per stage to a 3.2 tiles/s cap. A sprite targeting a ribbon moves at 80% of its current speed. |
| Collision and grace | Player/hunter contact occurs at a center distance of at most 2400 units (0.4 tile), using integer squared-distance comparison. A hit removes one of three lantern hearts, resets the combo, returns the player to the wave spawn, and grants 90 ticks (1.5 s) of collision immunity. At zero hearts, enter GameOver. |
| Turn buffer | Keep the latest cardinal turn for 12 ticks. Apply it at the next legal junction. A buffered turn is discarded after 12 ticks; no input may turn through a wall. |
| Dew-lights | 12 per wave. Each is worth 100 points times the current combo multiplier. Pickups less than 120 ticks apart increase the multiplier up to x4; a longer gap resets it to x1. Every four collected lights add one ribbon charge, up to three. |
| Ribbon | One active ribbon at a time. B places it along the player's current heading and consumes one charge for the selected short pattern or two for the long pattern. L selects short (2 cells); R selects long (4 cells). Duration is 150 ticks (2.5 s). A sprite within four tiles chooses the ribbon endpoint as its target, making the lure deterministic and visible. If a ribbon is already active or the player lacks charge, B spends nothing and the HUD briefly explains why. |
| Gate charge | Each wave has one distinct gate. A ribbon whose endpoint is within one tile of that gate adds one charge every 30 ticks, up to three, for as long as that ribbon remains active. A opens a gate only when the player is within one tile and the gate has three charge. Opening the gate completes the wave after all 12 dew-lights are collected. |
| Near miss | Passing within 0.6 tile of a hunter without entering the 0.4-tile collision radius grants 150 points once per hunter per 90 ticks and preserves the current combo. It grants no light charge. |
| Wave/stage cadence | Three 45-second waves per stage (2,700 ticks each). Each wave contains 12 dew-lights, one gate, and its own deterministic layout seed. A ribbon whose endpoint is within one tile of that gate adds one charge every 30 ticks, up to three, for as long as that ribbon remains active. A opens a gate only when the player is within one tile and the gate has three charge. Opening the gate completes the wave after all 12 dew-lights are collected. Waves 1 and 2 remain in `Playing` through a 90-tick gate-complete intermission, then initialize the next wave. Clearing wave 3 enters `StageClear` for 180 ticks, then begins the next stage with a new seed. If the 2,700-tick timer expires before the gate opens, lose one heart, respawn at the wave spawn with 90 ticks of immunity, reset the timer, and preserve collected lights and gate charge. On every third stage, a Dusk Warden replaces the fourth ordinary sprite in wave 3. Each of its three plates cycles through a 30-tick telegraph and 45-tick exposed window; while a ribbon is live within two tiles, the moth can pass within 0.4 tile of the exposed plate to disable it. A correctly tagged Warden recoils harmlessly for 30 ticks; otherwise its body remains a normal collision hazard. All three plates must be disabled before the gate opens. |
| Attract | Fixed seed `0x474c_4301`; runs a deterministic 30-second (1,800-tick) route showing a pickup chain, a ribbon lure, a gate opening, and a near miss, then loops to the same seed. A or START begins a fresh run at any time. Attract awards no score and consumes no persistent record. |

**Risk/reward loop:** collect dew-lights to build score and a limited ribbon reserve; choose whether to spend a charge now to redirect a pursuer and energize a gate, or keep it for a later approach. A ribbon pulls danger toward its endpoint, so it can clear the player's route or deliberately draw a hunter onto the gate approach. Long ribbons cover more terrain and offer a longer lure but cost twice as much. The player must route the last collectibles and time the gate opening while the lure expires. Warden waves add a telegraphed timing test without copying a classic boss or enemy roster.

### Pursuer behavior and deterministic stage seeds

Represent four behavior roles, not recognizable characters: **Seeker** takes the shortest legal path to the moth; **Gardener** patrols an assigned loop and diverts to nearby dew-lights; **Cutoff** targets the player's predicted junction two tiles ahead; **Gatekeeper** patrols the active gate approach. If a valid ribbon target is in range, all roles temporarily pursue its endpoint. Compute paths on the generated graph with a fixed N/E/S/W neighbor order; break equal path costs with a role-specific rotation from the wave seed. No behavior reads wall-clock time, rendering state, audio state, or unseeded randomness.

## 2. Entities, Narrative Context & Ergonomics

### Entities and narrative context

The lantern moth is a small, fast-moving keeper of the glasshouse's night-blooming garden. Dew-lights are drifting stored light, not food or copied pellets. Dusk sprites are weather-like garden hazards; they are redirected, not killed. Phase gates are old glasshouse apertures that open when a ribbon routes enough light into their frames. The Dusk Warden is a larger, three-plate shadow that appears at the end of every third stage.

All entities are original procedural geometry and abstract effects. No dialogue, branded names, or existing character silhouettes are required. The HUD explains the immediate goal in plain terms: `12 dew-lights`, gate progress `0/3`, remaining hearts, combo, and the active ribbon cost/duration.

### State transitions

| State | Entry and behavior | Exit |
| --- | --- | --- |
| `Title` | Show controls and a static glasshouse vignette. No simulation movement. | A or START begins a fresh run; after 900 idle ticks enter `Attract`. |
| `Attract` | Fixed-seed 1,800-tick bot route; draw it without recording score or save-RAM progress, then loop the route from the same seed. | A or START begins a fresh `Playing` run. |
| `Playing` | Advance fixed simulation, wave timer, hunter AI, pickups, ribbon, gates, and event queue. | START pauses; clear wave 3 for `StageClear`; lose the final heart for `GameOver`. |
| `StageClear` | Freeze hazards and show the stage result for 180 ticks; no score-changing simulation. | Automatically initialize the next stage and enter `Playing`; START may enter `Paused`. |
| `Paused` | Preserve the prior resumable state and all timers; do not advance gameplay or audio-event scheduling. | START resumes the exact prior state. |
| `GameOver` | Freeze simulation and show score/best score and retry prompt. | START returns to `Title`; the next A/START starts a new run. |

Reset returns to `Title` and restarts the fixed attract route. Save/load restores the exact gameplay state, including the underlying resumable state when paused and the 90-tick inter-wave timer. Camera, renderer targets, particles, and audio voices are presentation state: clear/reinitialize them after load and never let them change simulation results.

### RetroPad ergonomics

Use D-pad and left-stick parity for movement. Normalize the left stick to four cardinal directions using a 0.30 radial dead zone; choose the larger axis, and break exact diagonal ties vertically. D-pad edges override the stick for that tick. A held direction repeats only after a junction accepts the buffered turn. Maintain a 12-tick turn buffer and the 90-tick post-hit grace defined above.

| Input | Action |
| --- | --- |
| D-pad / left stick | Move north, south, east, or west; same rules and turn buffer. |
| A | Open a fully charged gate when in range; on Title/GameOver, confirm/start. |
| B | Place the selected light ribbon if a charge is available. |
| X | Toggle Arcade Overhead / Dynamic Chase camera. |
| Y | Toggle the route/gate objective overlay; no gameplay effect. |
| L | Select the 2-cell, one-charge short ribbon. |
| R | Select the 4-cell, two-charge long ribbon. |
| START | Start, pause, or resume according to state. |
| SELECT | Cycle Low -> Medium -> High -> Ultra -> Low FX on a rising edge. Set `ferripak::set_button_label(0, SELECT, "Cycle FX Quality")`. |

If a controller exposes both D-pad and stick simultaneously, the D-pad direction wins for the current tick; reject contradictory opposing D-pad directions rather than guessing. START, A, B, X, Y, L, R, and SELECT actions are rising-edge actions; do not repeat while held. Never bind SELECT to a gameplay action.

### Deterministic save-state layout

Provide a fixed-size 144-byte little-endian envelope: 16-byte header plus 128-byte payload. Header: bytes 0-3 ASCII `GLC1`; 4-5 version `u16 = 1`; 6-7 header size `u16 = 16`; 8-11 payload length `u32 = 128`; 12-15 IEEE CRC-32 of bytes 16-143. Reject wrong length, magic, version, header, checksum, enum values, impossible positions/counters, or nonzero reserved bytes without mutating live state.

Payload offsets below are relative to byte 16 of the envelope:

| Offset | Size | Field |
| --- | ---: | --- |
| 0-7 | 8 | mode (Title=0, Attract=1, Playing=2, StageClear=3, Paused=4, GameOver=5), camera mode (Overhead=0, Chase=1), stage, wave, hearts, combo, ribbon charges, flags |
| 8-15 | 8 | player x/y as signed `i32` 1/6000-tile coordinates |
| 16-19 | 4 | buffered direction, buffer age, current direction, collision-grace ticks |
| 20-23 | 4 | current score `u32` |
| 24-27 | 4 | best score `u32` |
| 28-31 | 4 | elapsed gameplay ticks `u32` |
| 32-35 | 4 | current wave ticks remaining `u32` |
| 36-39 | 4 | gameplay RNG state `u32` (zero is invalid) |
| 40-47 | 8 | dew-light collection mask `u64` |
| 48-51 | 4 | gate charge values, one byte each |
| 52-91 | 40 | four hunters: x `i32`, y `i32`, behavior `u8`, decision timer `u8` each |
| 92-105 | 14 | active ribbon: x/y `i32`, direction `u8`, length `u8`, ticks remaining `u16`, gate id `u8`, flags `u8` |
| 106-107 | 2 | Warden plate health and phase; zero when no Warden is active |
| 108-109 | 2 | held-direction/button mask `u16` needed to avoid false input edges after load |
| 110-111 | 2 | state/inter-wave transition ticks remaining `u16` |
| 112-115 | 4 | stage seed `u32` |
| 116-119 | 4 | wave seed `u32` |
| 120-121 | 2 | Warden phase timer; zero when no Warden is active |
| 122-127 | 6 | reserved, must encode as zero and validate as zero |

Flags use bit 0 for the paused return state (`0` Playing, `1` StageClear), bit 1 for an active ribbon, and bit 2 for an active Warden; bits 3-7 must be zero. Hunter and ribbon coordinates use signed 32-bit sub-tile units so every coordinate on the 23-by-21 board is representable. The decoder must validate ranges and flags before committing the decoded value. The encoder must always produce the same bytes for the same logical state. A round-trip followed by 1,800 identical input ticks must produce byte-identical gameplay state. Persist only best score and furthest stage in a separate versioned, checksummed Ferripak save-RAM record; do not persist renderer or audio data there.

## 3. Four Graphics Quality Tiers

The game must read `ferripak::quality()` at startup and whenever it changes. Map `Quality::Low`, `Quality::Medium`, `Quality::High`, and `Quality::Ultra` one-to-one to the matching in-game tier; default to High only when the SDK returns `None`. SELECT cycles the local tier on a fresh press and the HUD names the active tier. A later Core Options quality change resynchronizes the selected tier. Render-target/shader failures must safely fall back to the highest available tier and show requested and active tiers; never claim an unavailable effect is active.

The normal scene uses 1-unit floor cells, 0.45-unit-high opaque hedge/glass walls, translucent gate frames, procedural moth and sprite meshes, and small emissive dew-light meshes. Keep the maze silhouette readable from every camera and reserve unoccluded HUD space. Use the same lighting/material intent for two source variants: GLES2 shaders beginning `#version 100` with `attribute`/`varying`, `texture2D`, and `gl_FragColor`; and equivalent GL33-compatible `#version 330 core` shaders using `in`/`out`, `texture`, and explicit fragment outputs. Do not feed a GLSL ES 1.00 shader directly to a GL33 core context.

| Tier | Geometry and lighting | Shader / post-FX |
| --- | --- | --- |
| **Low** | Simplified low-poly moth, sprites, walls, gate frames, and dew lights; one directional moon key plus fixed ambient fill; fog beyond 18 tiles. | Lit/fog shader only, no render targets, bloom, reflection, or shadow pass. Keep emissive color and a small geometry halo so objectives remain legible. |
| **Medium** | Low geometry plus animated glass ribs and up to 12 short-lived spark particles; directional key and up to two point lights around the active objective. | Quarter-resolution bright-pass and separable blur bloom, contrast grade, and restrained vignette. No planar reflection. |
| **High** | Detailed low-poly moth and hunter meshes, gate rings, layered glasshouse plants; four point lights, object-scoped emission, floor plane with 0.7 alpha. | Half-resolution bloom plus a visibly distinct planar mirrored copy of moth, sprites, and gate on the glazed floor, faded by distance. Add color grade; reflection is not faked by tint alone. |
| **Ultra** | Multi-part showcase moth (wing pairs, body, lantern core), articulated Warden plates, glass arches, garden props, and contact-shadow meshes; metallic key/rim lighting. | High-tier reflection and bloom plus Fresnel rim shading, soft blurred contact shadows, and anti-aliased showcase details. Keep GLES2-safe shader complexity and a measured fallback path; Ultra is a presentation tier, not a platform-parity claim. |

The High floor reflection and bloom must both be obvious in a still image compared with Medium. Ultra must visibly add separate mesh parts, view-dependent Fresnel, and soft—not hard-edged—contact shadows. Quality changes cannot alter gameplay, collision, audio event order, RNG, attract behavior, or saved bytes.

## 4. Sound, Camera Modes & Juice

Use only procedural `ferripak::audio::play` sounds, scheduled from gameplay events. The SDK emits 800 stereo frames after each 60 Hz update at 48 kHz; its current API duplicates each oscillator into stereo, so do not imply that individual cues have independent pan controls. Synthesize original short sine glides and noise bursts; cap each cue at 240 ms and 0.10 volume, keep at most two new cues per update, and coalesce/cool down repeated near-miss or lure cues. No recordings or recognizable melodies.

| Event | Synth cue proposal |
| --- | --- |
| Title confirm / wave start | Sine 440->660 Hz, 100 ms, 0.06; wave-start is a two-note 440/660 Hz arpeggio over two updates. |
| Attract start / attract finish | Sine 330->440 Hz, 70 ms, 0.035 at start; a soft 523 Hz, 80 ms cue at the deterministic demo's finish. |
| Dew-light pickup | Sine 520->780 Hz, 90 ms, 0.055; shift the start pitch upward by 80 Hz per combo tier. |
| Combo x2/x3/x4 | Three short sine notes 660/784/988 Hz, 55 ms each, one note per milestone; no repeated stinger for every pickup. |
| Ribbon deploy | Sine 330->495 Hz, 80 ms, 0.05. |
| Ribbon expires | Sine 440->330 Hz, 60 ms, 0.035; suppress if the game is paused or the ribbon was replaced by a stage transition. |
| Hunter redirected / ribbon target acquired | Sine 740->520 Hz, 100 ms, 0.045; one cue per hunter per 30 ticks. |
| Gate charge | Sine 220->440 Hz, 100 ms, 0.05; raise pitch on charge 1, 2, and 3. |
| Gate opens / wave clear | Sine 523/659/784 Hz, 80 ms per note over three updates, 0.065. |
| Near miss | Sine 880->1040 Hz, 45 ms, 0.04; cooldown 30 ticks. |
| Hit / heart lost | Sine 150->75 Hz, 180 ms, 0.07 plus a 25 ms noise burst at 0.025. |
| Respawn | Sine 220->330 Hz, 90 ms, 0.04. |
| Warden telegraph / plate hit / defeat | Noise 35 ms at 0.035 for telegraph; sine 180->360 Hz at 0.06 for plate hit; 523/659/784 Hz three-note stinger at 0.07 for defeat. |
| Pause / resume | Sine 330 Hz, 60 ms, 0.04. |
| Game over | Sine 330->110 Hz, 220 ms, 0.07. |
| FX tier changed | Sine 660->880 Hz, 50 ms, 0.035. |

**Camera modes:** Arcade Overhead is a fixed, readable three-quarter overhead composition with the entire maze visible. Dynamic Chase uses a critically damped focus spring (`k = 0.18`, damping `0.52` per update), follows the moth only within a bounded 1.5-tile offset, eases out to frame a gate opening, and widens during the Warden reveal. Snap the camera to its resting pose on pause, title/attract, and save-state load. X toggles modes; a supported Core Camera Mode override takes precedence over X. Camera motion does not depend on FX tier. Offer a reduced-motion option or input toggle before release; with reduced motion enabled, disable shake, bank, and camera sweeps while preserving both modes' framing.

**Juice and readability:** On a hit, freeze only presentation for 4 frames (never the simulation), shake for at most 10 frames with amplitude capped at 0.18 tile, flash the lost-heart icon, and preserve the 90-tick gameplay grace. Use a short 2-frame spark burst on dew pickup, a distinct ring pulse on gate charges, and a three-step score pop for combo milestones. A StageClear camera sweep and particles may decorate the 180-tick clear, but must be deterministic and disabled/shortened for reduced motion. Do not use screen shake or hit-stop to hide collision outcomes.

## 5. Clean Domain-Driven Module & Test Architecture

Keep gameplay as pure deterministic Rust with no `raylib` types, imports, or calls. `raylib` belongs only to the wasm32 cartridge/rendering boundary. Use `crate-type = ["cdylib", "rlib"]` so integration tests can import the game library. Keep every `src/**/*.rs` file at or below 450 LOC, targeting 150-320 LOC; split a file before it approaches the cap. No monolithic `gameplay.rs` or `visuals.rs`, and no inline `#[cfg(test)]` blocks in `src/**/*.rs`.

```text
games/glimmer-circuit/
├── Cargo.toml
├── RESEARCH.md
└── src/
    ├── lib.rs                    # <=180 LOC: thin cartridge shell and SDK bridge
    ├── gameplay/
    │   ├── mod.rs
    │   ├── state.rs              # pure state, enums, snapshots, event records
    │   ├── entities.rs           # grid, moth, hunters, lights, ribbons, gates
    │   ├── input.rs              # RetroPad/stick normalization and edge buffering
    │   ├── rules.rs              # pure tick, scoring, transitions, emitted events
    │   ├── physics.rs            # integer movement, junctions, collisions
    │   ├── stages.rs             # seeded procedural layouts, wave/boss schedule
    │   ├── bot.rs                # deterministic attract/autopilot intent
    │   └── save.rs               # fixed binary state and persistent-record codecs
    ├── visuals/
    │   ├── mod.rs
    │   ├── scene.rs              # gameplay snapshot -> immutable draw frame
    │   ├── meshes.rs             # procedural scene and showcase meshes
    │   ├── shaders.rs            # paired GLES2/GL33 shader sources
    │   ├── postfx.rs             # capabilities, tier plans, fallbacks
    │   └── hud.rs                # HUD and readable tier/status text
    ├── fx_audio/
    │   ├── mod.rs
    │   ├── synth.rs              # deterministic event-to-cue scheduler
    │   └── camera.rs             # camera rigs and reduced-motion behavior
    └── tests/
        ├── gameplay_rules.rs
        ├── bot_determinism.rs
        ├── save_roundtrip.rs
        └── audio_camera.rs
```

`src/lib.rs` owns SDK labels, quality synchronization, input sampling, calling pure `gameplay::rules`, converting snapshots into visuals, and scheduling event cues. It must contain `#[cfg(target_arch = "wasm32")] ferripak::game!(GlimmerCircuit);`, with the macro at the wasm32 cartridge boundary. Keep snapshots/events as small owned data so rendering cannot mutate game state. `visuals::postfx` reports requested and active tiers; it owns capability fallback, not gameplay. `fx_audio::camera` consumes snapshots but cannot feed camera data back into rules.

### Required integration tests

- `tests/gameplay_rules.rs`: fixed-tick movement, wall/junction turn buffering, scoring/combo, ribbon cost/lure, gate charging/opening, hit grace, three-wave/stage/boss cadence, all state transitions.
- `tests/bot_determinism.rs`: two 1,800-tick attract runs with the fixed seed yield identical state/event traces, exercise a pickup, ribbon, gate, and near miss, and never write score/save progress.
- `tests/save_roundtrip.rs`: exact 144-byte header/payload offsets, CRC and reserved-byte validation, malformed input leaves live state untouched, byte-identical re-encode, and identical future state after 1,800 identical inputs.
- `tests/audio_camera.rs`: every gameplay event maps to a deterministic bounded cue or is explicitly silent; cue scheduler honors cooldown/voice budgets; both cameras and Core override behave as specified; pause/attract/reduced-motion suppress camera movement; FX tier planning falls back truthfully.

Use `cargo test -p glimmer-circuit` from `games/` for the host integration suite. Avoid making a test depend on raylib initialization or rendering hardware.

## 6. QA Verification Contract

The deterministic attract/autopilot bot is a release test driver as well as a title-screen feature. From a clean seeded state it must produce 1,800 frames of active, varied gameplay without human input. Its route must visibly include the intended pickup/combos, a live ribbon drawing a pursuer, gate charging/opening, and a narrowly avoided hazard; it must not get stuck or rely on unsafe, nondeterministic timeouts. Expose a test-only gameplay driver through the library's `rlib` API rather than adding production-only cheats to the user-facing controls.

Run the game through the repository headless harness (no visible RetroArch launch) and record four separate 1,800-frame runs/screenshots, one each at Low, Medium, High, and Ultra. Fix the seed and inputs for all four runs. Capture the same named gameplay moments at the same frame numbers so tier comparisons are meaningful. Save evidence under ignored `.build/` paths, for example:

```text
.build/glimmer-circuit-low.ppm
.build/glimmer-circuit-medium.ppm
.build/glimmer-circuit-high.ppm
.build/glimmer-circuit-ultra.ppm
```

Verify that each run reports the requested/active tier, that Medium has quarter-resolution bloom without reflection, High has half-resolution bloom and a visible planar reflection, and Ultra has multi-part models, Fresnel edges, and soft shadows. Confirm the bot's state/event trace and serialized gameplay result match across quality tiers. Exercise SELECT cycling separately from the Core Options quality override. Test through whichever host is available; Raspberry Pi 3 Linux ARM64 is the implemented target, while macOS Apple Silicon remains experimental and requires explicit validation before any parity claim.

**Acceptance for Planner, Architect, Gameplay, Visual Artist, Sound & FX, and QA:** a developer can build the crate from `games/`, implement without guessing the movement/resource/wave/save rules, keep renderer dependencies out of gameplay, identify an explicit fallback for each FX capability, run four reproducible headless tier captures, and verify identical simulation behavior across all tiers.
