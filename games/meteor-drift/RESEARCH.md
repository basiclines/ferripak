# Meteor Drift 3D

Research and Architecture (REA) specification for the clean-room game in issue
[#54](https://github.com/basiclines/ferripak/issues/54). This document is a
build contract for Planner, Architect, Gameplay, Visual Artist, Sound & FX, and
QA. It describes a new game, not a port or a claim of platform parity.

## 1. Reference deconstruction and original twist

### Classic reference

The reference is the 1979 arcade game *Asteroids*. Its readable loop is
rotation plus thrust in open space, firing while preserving momentum, and
choosing whether to split large rocks early or clear small targets quickly.
Rocks split down through size classes; the more difficult small targets are
worth more. Collisions and the optional emergency escape trade a short-term
survival chance against the risk of returning into danger. Wave completion
raises pressure through larger starting fields. The arcade operations manual
describes four large rocks on the first wave, then six, eight, and ten on
successive waves; it also describes the two-way split, saucer threat, and
increasing value of smaller rocks. The exact point values and ship handling
varied between arcade and home versions, so do not treat a home conversion as
an authoritative physics measurement.

Reference source: Atari, *Asteroids Operations Manual*, TM-143, 2nd printing,
scanned copy: [Internet Archive arcade-game-manuals collection
(PDF)](https://ia800907.us.archive.org/23/items/arcade-game-manuals/Asteroids_TM-143_2nd_Printing.pdf).
The manual documents controls, scoring, hazards, and wave counts, but does not
specify the arcade game's per-frame acceleration, rotation, or collision
constants. The constants below are the exact, testable tuning targets for
Meteor Drift, not invented claims about the original cabinet.

### Meteor Drift rules and tuning

The game is a top-down 2D simulation presented in 3D. A survey skiff drifts
through a debris belt to recover unstable gravity cores. The player aims to
split meteoroids, then uses their exposed cores to bend shots into follow-up
targets before the shrinking safe radius removes room to maneuver. There are
no saucers, copied ship silhouettes, original game sounds, or recreated
screens. Use original names, geometry, palette, typography, and effects.

All rules advance at a fixed 60 ticks/second. A new run starts from seed
`0x4d445233`; restarting uses that same seed so a recorded input sequence is
replayable. Gameplay state uses signed
Q16.16 world coordinates and velocities, unsigned turn fractions, deterministic
integer collision checks, and a seeded xorshift32 generator. Convert controller
floats at the input boundary only. The attract bot, spawns, breakup angles,
and sound event choices derive from the saved seed; no wall clock or ambient
randomness enters gameplay.

| Rule | First-pass value |
| --- | --- |
| Safe arena | Radius 18.0 world units at wave start; contracting boundary bottoms out at 12.0 |
| World wrap | Toroidal 48x48-unit world; meteors and shots wrap at the outer box, never at the contracting ring |
| Boundary contraction | Lose 4.0 units across the first 3,600 active ticks of a wave (1/900 unit/tick); carry the final radius into the next wave, with a 0.5-unit reset recovery, clamped to 18.0 |
| Ship turn | Add/subtract 546/65,536 of a turn per tick (2.99927 degrees, 179.956 degrees/second); left/right reverse with no turn acceleration |
| Thrust | +0.0032 units/tick^2 in nose direction; speed capped at 0.20 units/tick |
| Coasting | Multiply each velocity component by 0.9995/tick; no instant stop on release |
| Brake (B or D-pad down) | Multiply velocity by 0.94/tick while held |
| Pulse fire | One shot every 9 ticks; at most 4 live shots; speed 0.24 units/tick plus ship velocity; expire after 78 ticks |
| Meteor radii | Large 1.60, medium 0.85, small 0.42 units |
| Meteor speed | Large 0.018-0.030, medium 0.026-0.040, small 0.034-0.050 units/tick; each component and breakup heading comes from the game PRNG |
| Core lens | A core lasts 240 ticks; shots within 5.0 units receive up to 0.0012 units/tick^2 radial acceleration toward its center, scaled linearly to zero at the radius; sum of all core forces is capped at 0.0024 units/tick^2; clamp bent-shot speed to 1.25 times its pre-lens speed |
| Gravity burst (X) | Requires 100 charge; creates a 36-tick, 6-unit-radius lens centered on the skiff with 0.0030 units/tick^2 acceleration; charge only from scored core-lensed hits, +20 per hit |
| Combo | 120 ticks from one scored hit to the next; each follow-up increments multiplier to a cap of 4x; a miss/timeout resets to 1x |
| Lives and respawn | 3 lives; 90 ticks of collision immunity after respawn; player can still steer and fire |
| Ship collision | One damage event per overlap; 90-tick immunity prevents repeated collision drain |
| Score | Large 10, medium 30, small 70 base points, multiplied by combo; a core-lensed meteor hit adds 25 before combo |

Use a 2.5-unit minimum initial meteor spawn distance from the skiff and reject
spawn candidates within 7.0 units, retrying at most 16 deterministic
candidates before choosing the farthest candidate. The opening wave begins
with four large meteors. Waves two and three begin with six and eight; later
waves begin with ten, then add a 2% speed multiplier per wave to a 35% cap.
Destroying a large meteor makes two medium fragments; destroying a medium
makes two small fragments; small meteors disappear. One medium child in each
large breakup carries a core flag. Destroying that child exposes the core lens.
The Corefront anchor is an exception to ordinary large-meteor breakup: it
splits into two medium children and guarantees the core flag on one of them.
The increasing value of small targets makes clearing fragments lucrative;
delaying their cleanup keeps a core-bearing fragment and its tactical lens in
play, but gives the arena more time to close. Core-lensed hits are the
high-risk route to charge and combo points.

Process each active tick in a fixed order: latch input edges; update skiff and
cooldowns; spawn a requested shot; move meteors in ascending stable-ID order;
apply core forces and move shots in ascending stable-ID order; resolve
collisions by shot ID then meteor ID (a shot is consumed by its first hit, and
new fragments cannot be hit until the next tick); apply score/combo/events; advance arena
and wave timers; then resolve state transitions. Entity-pool slots are reused
by lowest free slot, while IDs increase monotonically from the saved ID
counter. This order makes simultaneous splits, shots, and collisions
reproducible.

When all meteors are cleared, enter `StageClear` for 90 ticks, award a 100-point
wave bonus, then seed the next wave. A run ends on the last ship loss. The
initial game has no separate boss; every fourth wave is a Corefront wave with
one large, slow anchor meteor and the ordinary wave field. This keeps the
cadence implementable without a second combat system. The boundary
is a visible hazard ring: crossing it costs one life, never teleports or
wraps the skiff. Meteors and shots wrap at the outer 48x48-unit world edges,
not at the contracting safe radius.

## 2. Entities, context, state, and ergonomics

### Entities and narrative

- **Survey skiff:** one life-limited, inertial player craft with heading,
  position, velocity, firing cooldown, invulnerability timer, and gravity
  charge.
- **Meteors:** three faceted size classes with stable IDs, velocity, angular
  drift, and a core-bearing flag on one medium child per large breakup.
- **Gravity cores:** short-lived anomalies left by core-bearing fragments.
  Their lens bends nearby projectiles toward the core; successful bent hits
  award charge and combo credit.
- **Pulse shots:** short-lived player projectiles. Their initial velocity
  includes the skiff's current velocity. Core forces can bend their later
  trajectory.
- **Arena ring:** the timed, contracting survival boundary. Its warning
  intensity and HUD countdown make the shrinking safe radius legible before
  it becomes lethal.
- **No pickups or separate dialogue:** the core is an active spatial hazard
  and opportunity, not a collectible menu item. Brief title and stage text
  give the salvage-run context without interrupting play.

### State transitions

`Title/Attract -> Playing -> StageClear -> Playing` is the normal loop.
`START` toggles `Playing`, `StageClear`, or `GameOver` to `Paused`; pausing
stores the exact return state, and `START` from `Paused` restores it. From
`Title/Attract`, `A` or `START` starts a run; after 120 title ticks, the
deterministic attract pilot begins a demo run. Any gameplay input during the
demo transfers control to the player without resetting the current world.
`Playing -> GameOver` occurs after the final life is lost; `A` or `START`
restarts from a newly initialized seed. `GameOver -> Title/Attract` is also
available by `SELECT` plus `START` held for 60 ticks. `StageClear` advances
after 90 ticks or immediately on `A`; pause freezes the stage-clear timer.

Each scored impact can apply a presentation-only hit stop: 3 ticks for large,
2 for medium, and 1 for small meteors. At most one hit-stop begins per tick;
gameplay timers and entities remain frozen for those ticks, while a separate
real-tick counter expires the effect. Camera shake is seeded from the impact
ID and decays over 12 ticks, so the same replay produces the same shake.

### RetroPad ergonomics

| Input | Action |
| --- | --- |
| D-pad left/right, or left stick X | Rotate left/right; digital and analog intent are combined and clamped |
| D-pad up, or left stick Y up | Thrust forward |
| D-pad down, or left stick Y down | Brake/stabilize; same behavior as B |
| L/R shoulders | Alternate digital rotate-left/rotate-right bindings for controllers that prefer shoulder steering |
| A | Fire pulse; on title or game over, start/restart |
| B | Stabilize drift (same as down) |
| X | Spend a full gravity charge on the skiff-centered burst |
| Y | Toggle Arcade Overhead / Dynamic Chase camera |
| START | Start, pause, or resume |
| SELECT | Cycle FX quality Low -> Medium -> High -> Ultra -> Low |

Read `ferripak::buttons(0)` and `ferripak::stick_left(0)` each update. Apply
`ferripak::apply_deadzone(axis, 0.18)` to each analog axis, preserving the
remaining range. Combine D-pad and stick axes, clamp to [-1, 1], and let
opposite inputs cancel. Tap actions use rising edges from a saved held-button
mask. Buffer fire for 6 ticks while a shot slot or cooldown is unavailable;
buffer the gravity burst for 6 ticks while charge is exactly 100. Do not buffer
pause or camera changes. A buffered action is discarded on death, pause, or
state transition. This makes button timing forgiving without causing a stale
shot/burst after a menu transition.

### Deterministic save state

Save exactly 16 header bytes plus an 8,192-byte payload. All integers are
little-endian. Header layout:

| Offset | Bytes | Meaning |
| --- | ---: | --- |
| 0 | 4 | ASCII `MDR3` |
| 4 | 2 | Schema version, currently 1 |
| 6 | 2 | Header length, 16 |
| 8 | 4 | Payload length, 8,192 |
| 12 | 4 | CRC-32/ISO-HDLC of the complete payload |

Payload offsets are fixed; unused bytes and all reserved fields must be zero.
Reject wrong magic/version/length/checksum, invalid enum values, impossible
counts, or duplicate entity IDs before mutating live state.

| Payload offset | Bytes | Fields |
| --- | ---: | --- |
| 0 | 44 | Simulation tick `u64`; PRNG state `u32`; mode, pause-return mode, lives, flags (`u8` each); score `u32`; wave, combo, combo timer, fire cooldown, burst cooldown, burst charge (`u16` each); wave tick `u32`; arena radius and shrink rate (`i32` Q16.16 each) |
| 44 | 32 | Skiff: x/y/vx/vy (`i32` Q16.16), heading (`u16` turn fraction), immunity, respawn, hit-stop, buffered-fire and buffered-burst timers (`u16`), held buttons and reserved zero bytes |
| 76 | 20 | Bot mode, bot decision timer, and reserved zero bytes |
| 96 | 2,560 | 80 meteor slots x 32 bytes: active/size/flags, stable ID, x/y/vx/vy, heading, spin, integrity, age and reserved bytes |
| 2,656 | 768 | 32 shot slots x 24 bytes: active/flags, stable ID, x/y/vx/vy and reserved bytes |
| 3,424 | 768 | 32 core slots x 24 bytes: active/charge flags, stable ID, x/y, age, lifetime, radius and reserved bytes |
| 4,192 | 4,000 | Zero padding for forward-compatible fixed payload size |

Set `Game::STATE_CAPACITY` to 8,208 bytes: 16 header bytes plus the fixed
8,192-byte payload. The meteor pool covers the 70 simultaneous pieces possible
when ten large meteors have all split; core capacity covers cores persisting
across the 90-tick clear interval into a new wave. Keep the saved PRNG state
nonzero, and save the next stable entity ID so slot reuse cannot change future
collision order.

The best-ever score is persistent save RAM, not simulation state. Encode it as
a versioned 8-byte record in `ferripak::save`; loading a state restores the
current run score but never rolls back the best score. `load_state` decodes to
a temporary state, validates completely, then swaps it in atomically. Save
state contains no GPU handles, audio voices, framebuffer data, pointer values,
or wall-clock timestamps. Reset/reload clears transient rendering and audio
queues and re-seeds the run from the serialized simulation seed or the
documented new-run seed path.

## 3. Graphics quality tiers

Read `ferripak::quality()` at startup and when it changes. Map
`Quality::Low|Medium|High|Ultra` directly to the four game presets; when the
Core has no quality value, default to High as Snake 3D FX does. Import
`ferripak::button::SELECT` and call
`ferripak::set_button_label(0, SELECT, "Cycle FX Quality")`.
On a rising edge of SELECT, cycle to the next preset and show its name in the
HUD. A Core Option update is adopted immediately; if an update and SELECT edge
arrive on the same tick, the explicit SELECT cycle wins. Geometry and gameplay
collision remain identical at every tier. Allocate render targets lazily,
rebuild them on resolution changes, and fall back to the highest fully
available lower tier with the active tier named in the HUD.

Keep shaders within GLES2 capability. The primary shader pair uses GLSL ES
`#version 100` syntax and `attribute`/`varying`, `texture2D`, and
`gl_FragColor`. Where a desktop GL 3.3 path is used, provide a matching
`#version 330 core` variant with the same uniforms and visual result; do not
make desktop-only shader features a prerequisite for the GLES2 cartridge.
Metal/Vulkan translation is experimental and must be recorded as unverified
until tested on that target.

| Tier | Geometry and lighting | Post-processing and visible distinction |
| --- | --- | --- |
| **Low** | Meteors are 8-12 face low-poly icospheres, skiff is a three-piece wedge, shots are emissive quads, cores are simple rings. One ambient term plus one fixed directional light; no dynamic light allocation. | Direct render, no offscreen targets or blur. Highest contrast silhouette palette and a thin contraction ring keep play readable. |
| **Medium** | Same gameplay meshes with 20-32 face meteor variants; add two-frame thruster/shot trails and depth-faded nebula particles. One emissive core light, capped at 8 visible particles per meteor event. | Quarter-resolution bright-pass plus separable 5-tap bloom; low-density fog. This is visibly brighter and softer than Low, with no floor reflection. |
| **High** | Same collision proxies; 40-64 face meteor shells with authored crystal-seam bands, a specular rim, and up to four nearby dynamic core lights. Add 32 event-bounded debris particles. | Half-resolution bloom and planar arena reflection for the skiff, core, nearest meteors, and contraction ring at 0.22 opacity. Reflection is clipped below the arena plane; High must visibly differ from Medium even with bloom disabled. |
| **Ultra** | Multi-part showcase skiff (hull, canopy, engine nozzles, fins), fractured multi-shell meteors, nested core rings, and 64-96 face hero anchor. Use Fresnel rim shading, four dynamic lights, and soft contact shadows under the skiff and anchor. | Half-resolution bloom plus a second blur pass, soft-shadow map, lens glow, and a slow angled showcase camera interpolation. Preserve overhead gameplay readability; disable camera interpolation during the final 90 ticks of a wave. |

All tiers draw an unobscured gameplay silhouette, current score/combo, lives,
wave number, core charge, and an arena-radius cue. Limit post-FX target
dimensions to the active render resolution, clamp each to at least 1x1, and
avoid allocating Ultra resources before Ultra is selected. No tier may alter
shot collision or award points.

## 4. Sound, cameras, and juice

Create event sounds procedurally with `ferripak::audio::Sound` and
`ferripak::audio::play`. The SDK synthesizes at 48,000 Hz and emits 800 stereo
frames after each 60 Hz update. Its current `audio::play` API produces a
centered mono voice in the interleaved stereo stream; do not claim independent
left/right panning without an SDK change. Use short sine sweeps and bounded
noise, keep each cue at or below 0.20 seconds and 0.12 volume, and budget at
most two new cues per tick with no more than 8 planned concurrent voices.
Continuous thrust is a quiet 0.04-second tone/noise retriggered no more than
once every 4 ticks while thrust is held; do not allocate a persistent loop.

| Event | Synth cue |
| --- | --- |
| Menu/start/pause/resume | Sine 330->440 Hz, 0.06 s, volume 0.07; pause uses 440->330 |
| Thrust start | Sine 72->96 Hz, 0.04 s, volume 0.025; rate-limited as above |
| Pulse fire | Sine 520->780 Hz, 0.035 s, volume 0.05 |
| Large/medium/small meteor hit | Noise 0.06/0.035/0.02 s, volume 0.08/0.06/0.04, paired with a 110/220/440 Hz sine tick |
| Meteor split | Noise 0.10 s plus sine 180->360 Hz, volume 0.08 |
| Core reveal | Sine 260->1040 Hz, 0.16 s, volume 0.08 |
| Shot bends through a core | Sine 660->990 Hz, 0.07 s, volume 0.045, at most once per shot |
| Core-lensed hit / combo | Three ascending sine notes 523/659/784 Hz, 0.055 s each; issue every fourth combo level only |
| Gravity burst | Sine 180->720 Hz, 0.14 s, volume 0.09 plus a 0.04 s noise transient |
| Boundary warning | Sine 110 Hz, 0.08 s, volume 0.05, at most once per 60 ticks |
| Ship loss / game over | Sine 300->80 Hz, 0.18 s, volume 0.10; game over follows with a quiet 110 Hz note |
| Wave clear / Corefront | Four ascending 440/554/659/880 Hz notes at 0.06 s, volume 0.07; Corefront starts with a 90 Hz, 0.12 s warning |
| FX/camera change | Sine 440->660 Hz, 0.06 s, volume 0.05 |

Use two camera modes: **Arcade Overhead** is stable, orthographic, and aligned
to the play plane; **Dynamic Chase** is a restrained 30-35 degree perspective
that follows the skiff with a maximum 1.5-unit look-ahead and returns to
overhead during title, pause, and game over. Y toggles modes. Keep the whole
safe radius visible in either mode.

Juice is event-bounded and legible: 1-3 gameplay hit-stop ticks by size,
deterministic shake up to 4 pixels at 640x360 for a large collision, a 0.12 s
impact flash, a 12-tick core reveal ring, and combo text scaling from 1.0x to
1.35x before settling over 10 ticks. Cap screen shake to the same pixel
amplitude at higher resolutions by scaling with the virtual 640x360 viewport.
Visual/audio events must not change simulation results; reset and state load
clear their transient queues.

## 5. Domain-driven module and test architecture

`games/meteor-drift/Cargo.toml` is a workspace member with
`crate-type = ["cdylib", "rlib"]`, a normal `ferripak-sdk` dependency, and
`raylib` only under `cfg(target_arch = "wasm32")`. Keep gameplay modules
independent of raylib: gameplay accepts plain input values and emits
render-neutral snapshots/events; rendering consumes those snapshots.

```text
src/
  lib.rs                         thin cartridge shell, <= 180 LOC
  gameplay/
    mod.rs                       public rules facade
    state.rs                     modes, input frame, snapshot/event types
    entities.rs                  skiff, meteor, shot, core and bounded pools
    rules.rs                     state transitions, score, combo, damage
    physics.rs                   fixed-step movement, collision and lens force
    stages.rs                    deterministic wave/boundary composition
    bot.rs                       seeded attract pilot and QA driver
    save.rs                      8,208-byte codec and validation
  visuals/
    mod.rs
    scene.rs                      frame orchestration and GPU resource lifetime
    meshes.rs                     tiered original meshes and collision-independent draw data
    shaders.rs                    GLES2/GL33 shader variants and uniform setup
    postfx.rs                     target management, bloom, reflection, shadows
    hud.rs                        title, game HUD, pause, clear and game-over screens
  fx_audio/
    mod.rs
    synth.rs                      event-to-SDK sound mapping and cue budget
    camera.rs                     Arcade Overhead and Dynamic Chase transforms
tests/
  gameplay_rules.rs
  bot_determinism.rs
  save_roundtrip.rs
  audio_camera.rs
```

Keep every `src/**/*.rs` file at or below 450 LOC, targeting 150-320; split
helpers when a file approaches the cap. `src/lib.rs` only initializes the
shell, reads/persists SDK save RAM, gathers controls, invokes gameplay, and
passes snapshots/events to visuals and audio. Include
`#[cfg(target_arch = "wasm32")] ferripak::game!(MeteorDrift);` there; host
tests compile the `rlib` without creating a graphics context. No monolithic
`gameplay.rs` or `visuals.rs`. No inline `#[cfg(test)]` blocks in `src/`.
Integration tests exercise public interfaces and deterministic fixtures.

Tests must cover: movement caps, arena crossing and life loss, meteor split
counts, score/combo expiry, buffer expiry, core lens and burst charge,
wave/corefront composition, bot outputs for a fixed seed over 1,800 ticks,
same-input replay equality, save/load round-trip at title/playing/paused/
stage-clear/game-over, corrupted/truncated state rejection without mutation,
all event-to-sound mappings staying under the cue and gain budgets, and camera
mode bounds keeping the entire safe arena in view.

## 6. QA verification contract

Expose one deterministic attract/autopilot driver used by the title demo and
headless QA. It takes an explicit seed (`0x4d445233` for the acceptance run),
simulates at exactly 60 ticks/second, uses no host input unless an override is
requested, and exercises thrust, rotation, pulse fire, braking, core lens
hits, a gravity burst, at least one combo, a wave transition if reachable, and
the contracting boundary warning within 1,800 ticks. The bot chooses targets
and action windows from the same deterministic state and may not depend on
render quality or wall-clock time.

For QA, run 1,800 frames (30 seconds) once per preset with the same seed and
capture a separate screenshot at frames 300, 900, and 1,799 for each preset.
Set the Core quality option before load, then confirm the visible HUD tier;
also verify that SELECT cycles all four tiers and that a Core Option change
updates the active tier. Retain the frame count, seed, selected tier, screenshot
paths, game/core revision, and input script with the results. The four images
must show visibly distinct Low/Medium/High/Ultra presentation while gameplay
score, wave progression, and event sequence remain identical. Run the
deterministic bot, rule, state-codec, audio-budget, and camera tests on host;
build the cartridge for wasm32 and exercise it with `ferripak-headless` or the
headless RetroArch harness. Do not open visible RetroArch as part of this QA
contract.
