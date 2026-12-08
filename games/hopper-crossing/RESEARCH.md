# Hopper Crossing 3D — Research & Architecture Specification

**Issue:** [#37](https://github.com/basiclines/ferripak/issues/37)

**Branch base:** `origin/main` at `30ac99659a504b9ad790addefa4e67834af0ed15`

**Game directory:** `games/hopper-crossing`

**Status:** Research specification for Planner, Architect, Gameplay, Visual Artist, Sound & FX, and QA.

## 1. Reference deconstruction and original twist

### Clean-room reference

The reference is the arcade lane-crossing loop popularized by *Frogger*: move in discrete hops through opposing traffic, use moving river carriers as temporary safe ground, reach a goal before the countdown expires, then repeat with denser/faster hazards. The tension comes from committing to a landing point while hazards continue moving, alternating between a predictable road and a less predictable river, and deciding whether to take a short dangerous route or wait for a safer opening. The player's limited lives make every missed landing costly; a timed bonus and optional pickups reward efficient routes rather than passive waiting.

Treat the original as a mechanical reference only. The arcade overview describes a 60-second crossing timer, five traffic lanes followed by a river, varied lane speeds, and submerged platforms. The Parker Brothers manual lists ten points for a forward jump, a 50-point home arrival, 1,000 points for five arrivals, 200-point bonus targets, and ten points per remaining tick. Exact movement cadence, collision boxes, and per-lane velocity vary among ports and revisions; do not present one unverified implementation's pixel timings as universal arcade constants. Reference reading: [Parker Brothers Frogger user manual](https://manualzz.com/doc/10611849/parker-brothers-frogger-user-manual) and [Retrocean arcade overview](https://retrocean.com/arcade/frogger/).

### Ferripak interpretation and constants

Use a deterministic 60 Hz simulation (`dt = 1/60 s`), integer world ticks, Q8.8 positions in 1/256-cell units, and Q16.16 lane velocities in cells/second. Round velocity once when building a stage and derive each lane position from its seed phase plus integer tick; do not accumulate floating-point drift. The board is 11 columns wide and 13 rows tall: start apron, five traffic lanes, one safe median, five cryo-river lanes, and three beacon docks in the destination apron. A courier has three deliveries per stage; each delivery selects a different dock using the stage seed. This uses the recognizable crossing rhythm without reproducing a cabinet layout, art, naming, audio, or level map.

| Rule | Baseline |
| --- | --- |
| New run | 3 lives and 3 charge units (one rewind); 3 charge units equal one rewind |
| Hop | One orthogonal cell; 10 ticks (0.167 s) from takeoff to landing, smoothstep visual interpolation only |
| Input buffer | One pending direction, valid for 8 ticks; newest fresh direction replaces it |
| Landing grace | 3 ticks of collision immunity after a completed hop; no immunity while riding |
| Lethal-hit grace | 6 ticks to spend a charged rewind before one life is committed |
| Stage timer | 4,500 ticks (75 s); pause and attract mode do not consume it |
| Traffic lane base speeds | 1.25, 1.55, 1.85, 1.40, 2.10 cells/s; alternate direction by lane |
| River carrier base speeds | 0.55, 0.72, 0.88, 0.62, 0.96 cells/s; direction alternates |
| Wave ramp | `speed = base * min(1.0 + 0.12 * (wave - 1), 1.60)`; round lane velocity to Q16.16 once at stage creation |
| Player / objects | Player collision radius 0.28 cell; vehicle footprint 0.72–1.65 cells; carrier lengths 1.7–2.6 cells |
| Near miss | Award one charge fragment when a traffic footprint passes within 0.35 cell of a grounded courier, once per hazard per stage |
| Rewind | A spends one of at most three charges (3 fragments each) and restores the gameplay snapshot exactly 120 ticks earlier (2 s); unavailable until 120 history ticks exist |

Traffic lanes have fixed seeded phase offsets and 3–5 vehicles each. River lanes carry 2–4 skiffs or ice rafts; one lane per stage has a 90-tick submerged interval after every 240 ticks (telegraph for 30 ticks, submerged for 90, surface for 120). A courier not supported by a carrier over water falls after the 6-tick lethal grace. Boundaries are lethal, not wrapping. Resolve swept player/hazard overlap at every simulation tick, including the takeoff and landing ticks, so the 10-tick hop cannot tunnel through a fast vehicle.

Attract play lasts 1,800 ticks and runs the same seeded rules without changing player score, best score, lives, persistence, or stage progress. A new stage advances the lane seed, applies the capped speed ramp, and changes carrier/submerge patterns. Completing three deliveries clears a stage; there is no separate boss. Every third stage ends with a 10-second **surge**: a clearly telegraphed moving icebreaker crosses one river lane, while the other safe routes remain available. This is a timed hazard set-piece, not a health-bar boss.

### Risk, reward, and rewind economy

Prioritize the current beacon dock, but let the player choose a safer detour or a risky direct line. A successful hop scores 10, delivery scores 100 plus `2 * remaining_seconds`, a full three-delivery stage grants 500, and a clean crossing with no life loss grants a 250 streak bonus. Collectible drift sparks add 50 points and one third of a rewind charge; only three charges can be held. Near-miss fragments create a second, skill-based charge source. Waiting is safe only on the median or a stable carrier because the 75-second timer keeps running.

Rewind restores the complete gameplay snapshot, including courier pose, hazards, timer, score, combo, stage/delivery selection, pickup state, lane phases, and PRNG state. Clear the history ring on a fresh run, respawn, and stage boundary so a rewind never crosses a life or stage transition; it is unavailable again until 120 new ticks have been recorded. Available rewind fuel, the committed-life count, and a 384-bit per-stage charge-reward ledger are outside the rewind timeline. Each spark or hazard has a stable stage reward ID and can award only once per stage, even if its pickup/collision state is rewound. Rewinding cannot refund spent fuel, duplicate charge rewards, erase an already committed life, or create a farming loop. On a fatal overlap, freeze the world for the 6-tick grace window; A rewinds if valid, otherwise commit one life and return the courier to the start apron. At zero lives, enter GameOver. Rewind is unavailable during Title/Attract, Paused, StageClear, or GameOver.

## 2. Entities, narrative context, and ergonomics

### World and state machine

The courier is an original autonomous cargo pod navigating suspended freight lanes above a cryogenic river to relight three beacon docks. Vehicles are hover-haulers and service drones; river carriers are modular maintenance skiffs and ice rafts; threats are a periodic submerging raft, a lane-wide wake, and the every-third-stage icebreaker. Collectibles are small charge sparks. Use abstract shapes and original color/material language; no recognizable amphibian character, original cabinet arrangement, branded vehicle, sound recording, copied sprite, or dialogue.

Required state transitions:

```text
Title -- 300 idle ticks --> Attract (deterministic 1,800-tick demo) --> Title
Title -- A/START --> Playing
Playing -- START --> Paused -- START --> Playing
Playing -- third delivery --> StageClear -- 60 ticks --> Playing (next stage)
Playing -- fatal grace expires with lives remaining --> Playing (respawn)
Playing -- no lives remain --> GameOver
GameOver -- A/START --> Title (fresh run; best score remains)
Any mode -- SELECT edge --> cycle FX preset (presentation only)
```

The attract driver uses fixed seed `0x48435033`, selects the next valid safe landing using the same collision/rules functions as human play, waits at most 18 ticks for a river gap, and uses a rewind only when its simulated candidate restores a non-lethal state. It must not bypass physics or issue a success-shaped teleport.

### RetroPad

| Input | Action |
| --- | --- |
| D-pad / left analog stick | Hop one cell in the strongest cardinal direction; digital and analog inputs share the same rule |
| A | Confirm/start; spend one rewind charge to restore 120 ticks during Playing or lethal-hit grace |
| B | Brake: while held, reduce courier carry speed to 35% and extend the current grounded wait; never stop the timer or moving hazards |
| X | Toggle Arcade Overhead / Dynamic Chase camera |
| Y | Toggle destination route ribbon and the rewind ghost-path preview |
| L / R | Duplicate one-cell left / right hop for shoulder-access play |
| START | Start from Title; pause/resume during play |
| SELECT | Rising-edge cycle Low -> Medium -> High -> Ultra -> Low; label port 0 with `ferripak::set_button_label(0, SELECT, "Cycle FX Quality")` |

Read `ferripak::quality()` at startup and each frame. Map `Some(Quality::Low|Medium|High|Ultra)` to the matching preset; use High only when the host returns `None`. A changed core option synchronizes the active preset. A SELECT rising edge also changes the preset and the HUD label; do not treat a held SELECT as repeated cycles. Rendering quality, camera, HUD visibility, hit-stop, particles, and audio voices are cosmetic and cannot change gameplay simulation.

For analog/digital parity, apply the SDK deadzone at 0.18. A D-pad edge or stick cardinal crossing of 0.55 queues exactly one hop. For diagonals, choose the axis with greater absolute magnitude; ties prefer the last successful hop axis, otherwise vertical. Re-arm an analog direction after returning below 0.35 for two ticks. Keep the 8-tick one-entry buffer while hopping, then consume it on the first legal landing. A direction held through a landing does not auto-repeat; a fresh edge is required.

### Deterministic saves

Use `STATE_CAPACITY = 8192`, a versioned, fixed-width, little-endian codec, and reject wrong magic/version, incorrect length, unknown enum values, nonzero reserved bytes, or CRC32 mismatch without partially mutating the live game. Save/load must yield the same next 1,800 gameplay ticks for the same input sequence. Do not serialize pointers, padding, raylib/GPU handles, wall-clock time, audio voices, or renderer resources. Rebuild cosmetic particles and camera smoothing after load. Save persistent best score separately through `ferripak::save`; never rewind or include that record in the gameplay timeline.

Binary envelope:

| Offset | Bytes | Field |
| --- | ---: | --- |
| 0 | 4 | ASCII magic `HCP3` |
| 4 | 2 | schema version, initially 1 |
| 6 | 2 | header size, exactly 16 |
| 8 | 4 | payload length, exactly 7,856 |
| 12 | 4 | CRC32/ISO-HDLC of payload bytes 16..7,871 |
| 16 | 128 | current gameplay state and non-rewindable meta |
| 144 | 7,680 | 120 fixed 64-byte history records, oldest-to-newest with unused entries zeroed |
| 7,824 | 48 | ring head/count, then zero-filled reserved bytes |

The 128-byte current-state section has this packed layout (offsets relative to byte 16): `0 mode:u8 (0 Title, 1 Attract, 2 Playing, 3 StageClear, 4 Paused, 5 GameOver), 1 stage:u8, 2 wave:u8, 3 deliveries:u8, 4 target:u8, 5 lives:u8, 6 combo:u8, 7 charge_units:u8 (0..9, 3 units per rewind), 8/10 current x/y:i16, 12/14 hop-from x/y:i16, 16/18 hop-to x/y:i16, 20 hop elapsed:u8, 21 pending direction:i8 (-1 left, 0 none, 1 right, -2 up, 2 down), 22 pending age:u8, 23 player flags:u8 (analog re-arm and hop state), 24 landing grace:u8, 25 lethal grace:u8, 26 held input:u16, 28 score:u32, 32 timer ticks:u16, 34 stage-clear ticks:u16, 36 simulation tick:u32, 40 stage seed:u32, 44 PRNG state:u32, 48..67 ten lane phases:u16, 68 pickup mask:u32, 72 carrier lane:i8, 73 carrier slot:u8, 74 carrier offset:u16, 76 committed-life ledger:u32, 80..127 384-bit charge-reward ledger`. The reward ledger bit is set once per spark or hazard reward ID in the stage and is not restored by rewind; clear it only at a stage boundary after clearing history. The attract driver is a pure function of the saved seed and tick, not separate mutable state. Stage/wave lane layouts, per-object offsets, and submerge schedules are derived deterministically from the stage seed and tick.

Each 64-byte history record has offsets relative to its record start: `0 tick:u32, 4..15 current/from/to x/y:i16, 16 hop elapsed:u8, 17 player flags:u8 (bit 0 hopping, bits 1-2 landing grace, bits 3-5 lethal grace, bits 6-7 zero), 18 target:u8, 19 deliveries:u8, 20 score:u32, 24 timer ticks:u16, 26 lives:u8, 27 combo:u8, 28..47 ten lane phases:u16, 48 pickup mask:u32, 52 carrier lane:i8, 53 carrier slot:u8, 54 carrier offset:u16, 56 PRNG state:u32, 60 held input:u16, 62 pending direction:i8 (-1 left, 0 none, 1 right, -2 up, 2 down), 63 pending age:u8`. HCP3 v1 records written before these fields were used contain zero in the upper flag bits and bytes 62-63, which decode as no lethal grace or pending input, preserving their compatibility. Object offsets and submerge phases derive from stage seed and tick. Do not include charge units, reward ledger, or committed-life ledger in history. In the 48-byte ring metadata, `0 head:u16, 2 count:u16, 4..47 reserved zero bytes`; the rewind target is derived from the current tick and record ticks. Require exactly 7,872 total bytes when loading.

## 3. Graphics quality tiers

Create one legible diorama camera framing the whole 11-by-13 board at 640x360. Keep the courier silhouette, safe landings, hazard footprints, and route/danger indicators high contrast. Use geometry and fragment shaders compatible with GLES2 / GLSL ES 1.00 (`#version 100`) and the raylib GL33 translation path: `attribute`/`varying`, `texture2D`, `gl_FragColor`, precision declarations for ES, no compute shaders, no geometry shaders, and no desktop-only syntax. Give every post-processing allocation a checked fallback to the next lower tier and show the actual active tier in the HUD; gameplay must not depend on render-target success.

All tiers retain the same solid-color base scene, camera framing, collision readability, and essential HUD. Scale effect counts and render-target use by the preset:

| Tier | Geometry, light, shader, and post-FX |
| --- | --- |
| **Low** | Flat-shaded, 6–10-face courier pod; boxy one-piece haulers, flat skiffs, faceted ice banks. One ambient term plus one fixed directional light, depth fog, no render targets, no reflections/bloom/shadows. Grounded hazards use distinct silhouettes and lane arrows; splash is a maximum of 6 cubes. |
| **Medium** | Add beveled pod/vehicle parts (up to 3 meshes each), emissive beacon cores and additive ghost trail (up to 12 segments). Opaque river; quarter-resolution bright-pass + two-pass separable bloom and a restrained color-grade/vignette shader. No planar reflection. One fixed light; no dynamic shadow map. |
| **High** | Add a planar mirrored copy of the river carriers and beacon lights in cryo-water, clipped/faded below the water plane; use half-resolution bloom and color grade. Add up to 4 moving headlamps as shader-fed point lights, animated lane emissive strips, up to 24 trail/impact motes, and a rippled Fresnel-like water edge. Keep reflection confined to river polygons and disable it if render-target allocation fails. |
| **Ultra** | Showcase-only multi-part courier pod (6–10 pieces), articulated haulers (up to 8 parts), skiffs, icebreaker, docks, and sculpted banks; dynamic chase/angled camera with safe whole-board framing. Add view-angle Fresnel to metal/ice, soft contact shadows (small 256x256 atlas or screen-space approximation), half-resolution bloom, rippled planar river reflections, ice mist and richer sparks (maximum 40). Preserve a direct-lit GLES2 fallback if any pass is unavailable. |

Use bounded mesh counts and reuse generated meshes/materials. No tier may alter hazard speed, collision visibility, objective contrast, or simulation results. Ultra is an optional desktop showcase, not a Raspberry Pi 3 performance promise.

## 4. Sound, camera modes, and juice

Schedule procedural `ferripak::audio::Sound` cues via `ferripak::audio::play`; the SDK emits 48 kHz, interleaved stereo, 800 frames per 60 Hz update (the same centered sample in left and right channels). Use only `Wave::Sine` and seeded `Wave::Noise`; cap each sound at 0.24 s, each cue at volume 0.10, and tracked concurrency at 8 voices with a summed peak-gain budget of 0.65. Keep a cue queue with at most two new sounds per update to avoid clipping on collision cascades. Use deterministic event-to-pitch mapping and throttle repeating lane ticks.

| Event | Synth cue and visual response |
| --- | --- |
| Hop start / landing | 180->360 Hz, 0.07 s sine; subtle 1-frame squash and a small landing ring |
| Vehicle near miss | 660 Hz, 0.045 s sine; brief cyan edge flash, no shake |
| Spark collected / charge gained | 520->780 Hz, 0.12 s sine; three short motes spiral into the pod |
| Carrier boarding / transfer | 240->330 Hz, 0.09 s sine plus low-volume 0.02 s noise; short water ripple |
| Submerge telegraph / surfacing | 110 Hz 0.14 s sine, then 440->660 Hz 0.10 s sine; pulsing lane warning for 30 ticks |
| Rewind start / end | 880->220 Hz, 0.18 s sine; reverse trail and 4-tick camera pull, then a short bright landing pulse |
| Hit / life committed | 130->65 Hz, 0.20 s sine with 0.025 s noise; 4-tick hit-stop, 8-tick shake capped at 0.18 cell |
| Dock delivery / stage clear | 523/659/784 Hz 0.08 s ascending sines, spaced 3 ticks; beacon bloom and restrained confetti |
| Surge icebreaker / stage-3 event | 95 Hz, 0.18 s sine; 30-tick visible warning, low-frequency rumble only while it crosses |
| Pause, resume, game over, FX change | 330 Hz, 0.06 s; no gameplay time passes while paused |

**Arcade Overhead** is the fixed oblique board overview with no camera translation; it is the default and keeps all lanes visible. **Dynamic Chase** eases toward the courier during hops but clamps to a framing rectangle that keeps at least the current and next two lanes visible; during dock arrival and surge it widens back to the full board. Camera interpolation is cosmetic, reset after save-state load, and never changes hitboxes. Screen shake is disabled in Attract and Paused; `B` does not suppress required telegraphs. Combo feedback escalates HUD tick size/color at 3 and 5 clean hops, resets on a hit, and never obscures the next safe landing.

## 5. Domain-driven module and test architecture

Use `crate-type = ["cdylib", "rlib"]` in the game's `Cargo.toml`. Keep gameplay pure Rust with no `raylib` dependency or graphics types in `src/gameplay/`; only the cartridge shell and `src/visuals/` may call raylib, guarded for WASM where needed. Keep every `src/**/*.rs` file at or below 450 LOC, target 150–320 LOC, split by domain responsibility, and keep every test under `tests/`. No inline `#[cfg(test)]` blocks in `src/**/*.rs`. Do not create monolithic `gameplay.rs` or `visuals.rs`.

```text
games/hopper-crossing/
├── Cargo.toml
├── RESEARCH.md
├── ARCHITECTURE.md                 # Planner/Architect scaffold deliverable
├── src/
│   ├── lib.rs                      # <=180 LOC: thin cartridge shell, quality/input bridge
│   ├── gameplay/
│   │   ├── mod.rs
│   │   ├── state.rs                # modes, state transitions, snapshots
│   │   ├── entities.rs             # courier, traffic, carriers, pickups
│   │   ├── rules.rs                # fixed-step collision/scoring/rewind rules
│   │   ├── stages.rs               # seeded lanes, wave and surge schedules
│   │   ├── bot.rs                  # deterministic attract driver through real rules
│   │   └── save.rs                 # bounded versioned codec and persistent record
│   ├── visuals/
│   │   ├── mod.rs
│   │   ├── scene.rs                # scene lifecycle and render orchestration
│   │   ├── meshes.rs               # shared and tier-specific generated geometry
│   │   ├── shaders.rs              # GLES2-compatible shader sources
│   │   ├── postfx.rs               # checked render targets and lower-tier fallback
│   │   └── hud.rs                  # title, gameplay HUD, warnings and menus
│   └── fx_audio/
│       ├── mod.rs
│       ├── synth.rs                # bounded event-to-wave cue queue
│       └── camera.rs               # overhead/chase mode and reduced-motion behavior
└── tests/
    ├── gameplay_rules.rs
    ├── bot_determinism.rs
    ├── save_roundtrip.rs
    └── audio_camera.rs
```

`src/lib.rs` implements `ferripak::Game`, sets the SELECT label, samples SDK input/quality, forwards a compact input frame, dispatches events to audio and visuals, and handles reset/save/load. Include `#[cfg(target_arch = "wasm32")] ferripak::game!(Game);`. `gameplay::rules` owns fixed-tick movement, swept collisions, buffering, grace windows, scoring and charge accounting. `gameplay::stages` owns seeded obstacle patterns and fixed-point lane speeds. `gameplay::save` owns all byte layout validation. `gameplay::bot` emits ordinary input intents and cannot mutate state directly. Keep visuals and audio event consumers read-only with respect to gameplay state.

## 6. QA verification contract

Provide a deterministic attract/autopilot path accessible to `ferripak-headless` or scripted RetroArch input. From a fresh state, seed `0x48435033` must produce repeatable gameplay for at least 1,800 frames (30 seconds) at 60 Hz with active hops, both road and river crossings, at least one carrier transfer, one near miss or spark collection, a delivery attempt, visible moving hazards, and an exercised rewind when the seeded scenario permits. Record event counts and a state/input digest; two identical runs must match exactly. Attract mode is non-recording: score, best score, lives, persisted save RAM and GameOver remain unchanged.

Capture **separate** screenshots after 1,800 frames at Low, Medium, High, and Ultra. Verify each capture reports the requested and actual tier; if a backend cannot allocate an effect target, report the lower active tier instead of claiming the requested effects rendered. Confirm High visibly differs from Medium through river reflections and half-resolution bloom; confirm Ultra visibly differs through multi-part meshes, Fresnel response and soft contact shadows. Keep screenshots outside installed game paths. Also verify:

- D-pad and analog stick produce the same single-cell moves; diagonals, repeat/rearm, 8-tick input buffer, 3-tick landing grace, brake and pause timing match the constants above.
- Same seed/input produces identical 1,800-tick state digest; rewind restores the exact 120-tick snapshot, consumes charge once, cannot refund committed lives or farm pickups, and is unavailable before history is full.
- Save/load round-trips exactly 7,872 bytes; malformed magic/version/length/CRC and reserved bytes are rejected without changing the prior live state. Post-load simulation matches the uninterrupted control run.
- Each mode transition and every listed gameplay/audio event is exercised; PAUSE freezes timer and lane phases. No gameplay or audio-camera test relies on inline tests.
- All source files stay <=450 LOC, `lib.rs` <=180 LOC, and gameplay has no raylib import. GLES2 shaders compile; target allocation failure falls back visibly and safely.

## Reference constraints and handoff

Classic reference details above are behavioral research, not a pixel-perfect reconstruction target. Planner and Architect should carry forward the constants, transitions, binary format, module boundaries, and QA observables as acceptance criteria. The named inspiration may be acknowledged in internal design notes; public-facing game copy uses **Hopper Crossing 3D** and original world terminology only. Do not copy reference artwork, animation frames, board maps, text, sounds, logos, or trademarks.
