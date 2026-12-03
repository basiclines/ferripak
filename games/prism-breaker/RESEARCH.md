# Prism Breaker 3D: Reverse-Engineering & Architecture Specification

Status: research handoff for Epic #3. This document is the implementation contract for the Planner, Gameplay, Visual Artist, Sound & FX, and QA lanes. Values below are the original Ferripak design, not measurements or copied data from a particular commercial game.

## 1. Reference Deconstruction & Original Twist

### Reference loop

The reference is the paddle-and-ball brick-breaker genre: aim a rebound with paddle position, clear a readable field of targets, and keep the ball above the drain. Its useful pacing principles are immediate launch, short feedback on every collision, a gradually faster rally, and a visible choice between a safe central return and a riskier edge shot. Do not copy any game's art, board layout, names, dialogue, sound recording, or trademark. Build the court, wave patterns, palette, and sound identity from the original prism vocabulary below.

### Deterministic playfield and physics

Run one authoritative simulation step per Ferripak frame (60 steps/second); never integrate using wall-clock delta time. The playfield is a 16 x 20 unit rectangle: `x = [-8, 8]`, `y = [-10, 10]`, with the drain at `y = -9.5`, the paddle centered at `y = -8.2`, and targets above `y = 0`. Keep the camera and rendering in 3D, but keep ball collision and scoring on this fixed 2D plane. Use swept circle-versus-AABB tests in stable object-ID order so a fast orb cannot tunnel through a brick and simultaneous hits resolve consistently.

| Quantity | Contract |
| --- | --- |
| Ball radius | 0.22 world units |
| Paddle | 2.4 wide x 0.38 deep; center clamped to `[-6.8, 6.8]` |
| Paddle speed | 0.22 units/frame at full digital or analog input |
| Precision | Hold B to use 0.10 units/frame |
| Launch velocity | 0.18 units/frame; always at least 35 degrees from vertical |
| Rally speed | `min(0.18 + 0.015 * (wave - 1) + 0.004 * consecutive_paddle_hits, 0.32)` units/frame; renormalize after every collision |
| Paddle rebound | Hit offset normalized to `[-1, 1]` maps to `[-55, +55]` degrees from vertical |
| English / spin | Paddle horizontal velocity contributes up to +/-14 degrees; store spin in `[-1, 1]`, add `spin * 0.0007` to horizontal velocity each tick, then decay spin by `0.992` |
| Collision grace | Separate contacts by at least 3 ticks; resolve an overlap once, then advance the orb 0.01 units along its outgoing normal |
| Drain grace | After a life loss, keep the replacement orb attached for 45 ticks; ignore drains for its first 12 ticks after launch |

Use the nearest contact normal for brick and wall reflections. A paddle hit uses both normalized impact offset and paddle velocity, then clamps the outgoing angle to 20–70 degrees from vertical so the ball cannot become nearly horizontal or trapped in a vertical loop. Add speed only after paddle contacts; brick chains reward accuracy without making every random brick hit accelerate play.

### Session, waves, scoring, and risk/reward

- Start with 3 lives and a score of 0. A lost orb costs one life; the last ball in a multi-orb rally costs a life only after it crosses the drain. The run ends when lives reach 0.
- A wave contains 8 rows x 12 columns (96 cells), with a deterministic layout generated from `(run_seed, stage, wave)`. The palette and cell pattern are original generated data, not a copied level map. A normal cell has 1–2 hit points; a Prism Core has 3.
- Waves 1–4 use increasing density and at most one Prism Core. Wave 5 is the stage guardian: one large, three-segment Prism Core with three hit points and a telegraphed horizontal sweep every 180 ticks. Each segment hit clears a blocker lane; the guardian never attacks the paddle or changes the deterministic simulation step.
- Clear the wave when every ordinary cell and guardian segment is removed. Enter `StageClear` for 90 ticks, award 500 points plus 25 per remaining life, then start the next wave. After wave 5, increment stage, reset wave to 1, and increase the base rally speed through the formula above, still bounded by 0.32.
- Award 10 points for an ordinary hit, 30 for a Prism Core hit, 50 for a split orb hit, and `25 * min(combo, 8)` for each uninterrupted target hit. A combo increments when any orb hits a target within 90 ticks of the previous target hit; a paddle contact does not break it, but a drain or 90-tick timeout does.
- The safe choice is to center the paddle and accept a predictable vertical return. Edge hits and imparted English bend the shot toward side pockets for higher combo potential, but narrow the recovery window. A Prism Core hit splits the active orb into three for 480 ticks (8 seconds), caps the active orb count at 3, and changes the arena palette for 300 ticks. All three are independently simulated; only the last drained orb costs a life. This produces a deliberate risk/reward choice between banking easy hits and steering a fast, split rally.
- Provide one pulse-catch charge per wave. An A-button rising edge within 10 ticks of an incoming paddle contact catches the orb if its center is within 0.65 units of the paddle front. The caught orb pauses for up to 36 ticks; release A to launch at the paddle's current aim, or auto-release at tick 36. A successful catch adds 0.5 combo level, but a missed pulse does nothing. Replenish the charge on the next wave.

### Original twist and presentation

Prism Cores are faceted targets that refract a strike into a timed triple-orb rally and recolor the court. Kinetic English bends a rebound according to paddle movement at impact; it is not random homing. The guardian's visible sweep telegraph lets players choose a safe return or exploit an opening. Use Ferripak-original crystal silhouettes, procedural wave arrangements, new colors, and synthesized effects only.

## 2. Entities, Narrative Context & Ergonomics

### Entities and narrative frame

The player is a small magnetic catcher defending a suspended light court. An energy orb disassembles unstable crystal cells and restores the arena's prism lattice. The narrative is communicated through abstract lighting, geometric motion, and short HUD labels; no dialogue or copied character designs are needed.

Entities are `Paddle`, up to three `Orb`s, `Brick` cells, `PrismCore` cells, the five-wave `Guardian`, `Pickup` (reserve for later content; do not make progression depend on it), `Particle`, and `Arena`. Gameplay owns stable numeric IDs, collision shapes, timers, score, and seeded random state. Visual and audio effects consume events from gameplay rather than changing collision or score.

### States and timing

`Title/Attract -> Playing -> StageClear -> Playing -> GameOver` is the primary flow. `Paused` overlays any live state and remembers the exact state and remaining timers to resume. On boot, show Title and launch a deterministic attract demonstration after 180 idle ticks. A gameplay input leaves attract mode without granting its demo score or best-score write.

During `Playing`, a new wave's first orb is attached to the paddle until A is pressed. A holds and repeats are not treated as new presses: A actions use rising edges. START pauses and resumes; pressing it during Title starts the game. A restarts after GameOver. `StageClear` lasts 90 ticks, then initializes the next wave. `GameOver` retains the final score until A or START begins a fresh run.

### RetroPad and input rules

Register labels at startup, including `ferripak::set_button_label(0, SELECT, "Cycle FX Quality")`.

| Input | Action and ergonomic rule |
| --- | --- |
| D-pad LEFT / RIGHT | Move the paddle left / right at 0.22 units/frame. Opposite directions cancel. |
| Left analog stick | Same movement as the D-pad; use `ferripak::stick_left(0)` and a 0.18 deadzone, then scale continuously to the same 0.22 maximum. Ignore vertical input. |
| A | Launch an attached orb; pulse-catch / release during play; restart at GameOver. The catch timing is the 10-tick window described above. |
| B | Hold for precision movement at 0.10 units/frame; can be combined with either movement source. |
| X | Toggle Arcade overhead and Dynamic chase camera; do not change physics or input. |
| Y | Toggle the non-interactive predicted-path guide. It draws only the next two wall/paddle reflections and never predicts a random or hidden outcome. |
| L / R | Move left / right at 0.10 units/frame as quiet shoulder-button alternatives to the D-pad. Opposite shoulders cancel; B does not stack to make them slower. |
| START | Start from Title; otherwise pause / resume. |
| SELECT | Rising edge advances Low -> Medium -> High -> Ultra -> Low. Changes graphics only. |

If A is tapped up to 8 ticks before an attached orb is ready, buffer the launch. Buffer movement for 6 ticks around wave respawn so the paddle can be repositioned before release. On first controller input, show a short, non-blocking control hint. Keyboard mappings should mirror these actions. Inputs are sampled once at the beginning of each simulation tick, with previous-button state saved for edge detection.

### Persistence and deterministic state

Implement `Game::save_state` / `Game::load_state` for RetroArch Save States, Rewind, and Netplay. Serialize every authoritative gameplay value and timer; derive meshes, camera interpolation, particles, and other presentation caches after load. The canonical v1 byte array is exactly 240 bytes, little-endian, with no Rust struct layout or padding:

| Absolute byte offsets | Size | Field |
| --- | ---: | --- |
| 0–3 | 4 | ASCII `PBR3` magic |
| 4–5 | 2 | Version `1` |
| 6–7 | 2 | Payload size `224` |
| 8–11 | 4 | CRC-32/ISO-HDLC of bytes 16–239 |
| 12–15 | 4 | Reserved, all zero |
| 16 | 1 | State bits 0–2: Title=0, Attract=1, Playing=2, StageClear=3, Paused=4, GameOver=5; when Paused, bits 3–5 store the state to resume; bits 6–7 are zero |
| 17–18 | 2 | Stage, zero-based |
| 19 | 1 | Wave in stage, 1–5 |
| 20 | 1 | Lives remaining, 0–3 |
| 21 | 1 | Guardian segments / hit points remaining |
| 22 | 1 | Flags: bit 0 pulse-catch charge available, bit 1 orb currently caught; all other bits zero |
| 23 | 1 | Reserved, zero |
| 24–31 | 8 | Simulation tick, unsigned 64-bit |
| 32–35 | 4 | Current score, unsigned 32-bit |
| 36–39 | 4 | Run seed, unsigned 32-bit |
| 40–43 | 4 | Gameplay PRNG state, unsigned 32-bit; zero is invalid |
| 44–47 | 4 | Paddle x, IEEE-754 binary32; paddle velocity is recomputed from the next sampled input |
| 48–49 | 2 | Title/attract elapsed ticks |
| 50–51 | 2 | StageClear ticks remaining |
| 52–53 | 2 | Combo count |
| 54–55 | 2 | Combo timeout ticks remaining |
| 56–57 | 2 | Prism-palette ticks remaining |
| 58–59 | 2 | Guardian ticks until next telegraph/sweep |
| 60 | 1 | Pulse-catch arm-window ticks remaining |
| 61 | 1 | Caught-orb release ticks remaining |
| 62 | 1 | Launch input buffer ticks remaining |
| 63 | 1 | Paddle-movement buffer ticks remaining |
| 64 | 1 | Respawn attachment delay ticks remaining |
| 65 | 1 | Post-launch drain-grace ticks remaining |
| 66 | 1 | Hit-stop ticks remaining |
| 67 | 1 | Reserved, zero |
| 68–69 | 2 | Previous sampled RetroPad buttons, unsigned 16-bit, for rising-edge handling |
| 70–71 | 2 | Reserved, all zero |
| 72–167 | 96 | Row-major brick cells; 0 empty, 1–2 normal hit points, 0x81–0x83 Prism Core hit points |
| 168–239 | 72 | Three fixed 24-byte orb slots; each is active u8, flags u8 (attached state), remaining split lifetime u16, x/y/vx/vy binary32 and spin binary32; slot index is the stable orb ID |

Timer fields freeze while Paused and resume unchanged. Title and Attract have distinct states and use the elapsed-tick field for the idle threshold/demo phase. Orb attachment, including the 45-tick post-life-loss delay, is explicit in the orb slot and respawn timer; collision grace, pulse-catch windows, guardian cadence, combo expiry, palette duration, hit-stop, launch buffering, and button-edge history are all preserved. Wave layout is regenerated from the run seed, stage, and wave; active cell health is stored. Presentation randomness must not affect gameplay, so it is not serialized. `best_score` and highest-cleared progress are persistent records, not save-state authority, and are loaded from SRAM.

Use finite floats only and normalize signed zero to positive zero when writing. Reject unknown versions, wrong lengths, CRC errors, nonzero reserved bytes, invalid enums/flags, non-finite or out-of-bounds values, invalid cell codes, impossible timer/state combinations, and an all-zero gameplay PRNG state without mutating the running game. Set `STATE_CAPACITY` to 240 and require the serializer to return exactly 240 bytes. A save/load round trip followed by the same input sequence must produce identical gameplay bytes, events, and scores.

Persist best score and highest cleared stage/wave separately in `ferripak::save` RAM: a fixed 32-byte `PBRB` v1 record with magic at 0–3, version u16 at 4–5, record length u16 at 6–7, best score u32 at 8–11, highest cleared stage u16 at 12–13, highest cleared wave u8 at 14, zero at 15, reserved zeros at 16–23, CRC-32/ISO-HDLC of bytes 0–23 at 24–27, and reserved zeros at 28–31. Invalid/empty SRAM initializes to zero; only a new best or a cleared wave writes it. Do not use save RAM as a substitute for the full save-state payload.

## 3. Four Graphics Quality Tiers

The visual system reads `ferripak::quality()` once at startup and when it changes. Map `Quality::Low`, `Medium`, `High`, and `Ultra` directly to the four presets. If the Core Option is Game Default (`None`), start at High. Track the previous core value so a changed Core Option takes precedence; a SELECT press cycles the local preset until the Core Option changes again. Display `FX LOW`, `FX MEDIUM`, `FX HIGH`, or `FX ULTRA` in the HUD. Implement the SELECT label exactly as shown in the controls section.

Use the Snake 3D FX tier model: each higher tier keeps the lower tier's readability and adds effects, rather than trading contrast for decoration. Keep silhouettes, orb trails, score, lives, and next-target hierarchy legible in every tier.

### Shared geometry, palette, and shader contract

Use a 12 x 8 logical brick grid mapped into the 16 x 20 court; make the outer lanes and drain visible. Low through High use a flat court, rectangular paddle, low-poly orb, and distinct brick outlines. Prism Cores have a unique diamond outline and three visible facets. Ultra may replace those with chamfered, multi-part showcase meshes but retains identical hitboxes and cell layout. Use a dark blue-violet court, high-luminance warm orb, and complementary cool crystal colors; color is never the only damage indicator.

Keep the common lit shader equations simple: world-space diffuse directional light, one bounded orb point light, emissive intensity, fog blend, and palette uniforms. Supply GLES2 `#version 100` shader sources and GL 3.3 `#version 330` equivalents with the same uniform names and math; do not pass an ES-only shader header to the desktop GL compiler. Avoid dynamic loops and unsupported derivatives in the shared baseline. Use a bounded uniform count and compile-time shader variants per tier.

| Tier | Scene and effects | Cost / target |
| --- | --- | --- |
| **Low** | Draw directly to screen. Lit 3D court and crisp flat silhouettes; one directional light plus one orb point-light uniform; distance fog starting at 18 units; thin court grid; at most 32 lightweight shatter cubes with deterministic lifetimes. No render texture, reflection, or post-processing. | Pi 3 GLES2 60fps target; keep geometry static and avoid per-brick allocations. |
| **Medium** | Render scene to a full-resolution target. Bright-pass and two separable blur passes ping-pong at quarter width/height. Composite with a gentle color-grade curve and vignette. Retain all Low geometry and lighting. | Limit full-resolution passes to scene and final composite; bloom textures are each quarter-resolution. |
| **High** | Render the arena and objects to a target; draw their reflected copy below the floor using `rlScalef(1.0, -1.0, 1.0)` and a semi-transparent floor. Add half-resolution separable bloom and dynamic emissive lighting on the active Prism Core / split orbs. | Half-resolution bloom; cap dynamic point lights at 4 and particles at 64. Use Low fallback if target creation fails. |
| **Ultra** | Desktop/4K showcase scene with multi-part/chamfered paddle and crystal meshes, metallic Fresnel response, soft contact-shadow blobs, blurred floor reflections, and edge anti-aliasing (post-process FXAA). Use the lower, angled showcase camera; preserve gameplay camera bounds and UI safe area. | Higher mesh and render-target budget; not a Pi 3 performance target. If a target or shader is unavailable, fall back to High and report the active fallback in the HUD. |

All offscreen tiers must recreate targets when the internal render resolution changes. Avoid per-frame shader compilation and GPU-resource allocation. If a shader or framebuffer is unavailable, surface one trace entry and use the next lower tier instead of a blank frame. The visual fallback does not alter `ferripak::quality()` or gameplay state.

## 4. Sound, Camera Modes & Juice

### Sound event palette

Schedule sound from gameplay events, not from draw calls. Use deterministic envelopes and event parameters; bound overlapping voices and coalesce repeated wall/brick ticks to avoid a harsh continuous buzz.

| Event | Procedural sound |
| --- | --- |
| Menu move / select | 220 Hz sine tick, 35 ms / 55 ms; select rises to 440 Hz |
| Launch | Sine glide 260 -> 520 Hz over 120 ms |
| Paddle bounce | Sine click plus a short noise transient; pitch 330 -> 520 Hz by normalized impact offset, with a small pitch rise for paddle English |
| Wall bounce | 180 Hz, 25 ms sine tick; throttle to one per 3 ticks |
| Ordinary brick hit | 440 Hz sine, 60 ms; raise pitch by 35 Hz per combo level, capped at 800 Hz |
| Prism Core hit | Three-note 523 / 659 / 784 Hz arpeggio over 180 ms |
| Orb split | 392 -> 784 Hz upward glide over 240 ms |
| Pulse catch / release | 180 Hz -> 90 Hz soft catch; 330 -> 660 Hz release |
| Guardian telegraph / segment break | 110 Hz low pulse at telegraph, then a short 660 Hz crystal strike on break |
| Combo milestone | 660, 784, 988 Hz rising three-note chime at combo 4 and each subsequent multiple of 4 |
| Wave / stage clear | 523, 659, 784, 1047 Hz four-note clear fanfare; stage clear adds a low 130 Hz impact |
| Life lost / GameOver | 260 -> 130 Hz descending glide; GameOver adds a 110 Hz final pulse |
| Pause / resume / quality change | Short 330 Hz UI tick; quality cycles add a 330 -> 660 Hz confirmation |

### Audio API constraint

The current SDK is the binding contract: `ferripak::audio::play` accepts procedural `Sine` and `Noise` voices; `ferripak::audio::flush` emits interleaved 16-bit stereo at 48 kHz after every `update`. The current `ferripak::sys::audio` raw import also specifies 48 kHz. There is no current `ferripak::push_audio_samples` function, no 44.1 kHz host path, and the SDK synth duplicates its mono mix to left and right.

Therefore implement the event palette above with the existing SDK synth and submit 48 kHz output; do not call a nonexistent 44.1 kHz or sample-push API, or send an extra raw batch alongside the SDK's per-frame flush. True 44.1 kHz source buffers or independent stereo panning require an approved SDK/Core audio change and are outside this research task. Retain this as an explicit platform/API constraint for the Sound & FX lane rather than silently claiming the requested feature is available.

### Camera and juice

- **Arcade overhead** is the default: a stable, slightly tilted view contains the full court and drain. Keep the paddle near the lower third; modestly track the orb only when multiple orbs remain on screen.
- **Dynamic chase** eases toward the primary orb for spectacle, but clamps its aim to keep the paddle and drain visible. X toggles modes; Y toggles the predicted-path guide. Ultra uses the dramatic lower showcase angle in its scene, while retaining the same court framing and HUD bounds.
- Use a 2-tick hit-stop only on Prism Core segment breaks and a 4-tick hit-stop on the final guardian break; freeze simulation and camera together, but continue audio and input sampling. Ordinary hits use no hit-stop.
- Camera shake is event-based and decays linearly over 8 ticks for a normal break, 14 for a Core break, and 20 for a life loss. Clamp shake below 0.18 world units; disable it with an accessible reduced-motion toggle.
- Give a successful paddle hit a one-frame orb flash and short trail; make split-orb trails distinct by hue. Show a compact combo multiplier near the active orb, then ease it back to the score HUD. Do not obscure an incoming orb, paddle, or drain.

## 5. Clean Module Architecture

The Planner creates the crate at `games/prism-breaker/` and adds it to the games workspace. Keep the following Rust split under `games/prism-breaker/src/`; `lib.rs` is the SDK entry point, not the home for game rules:

| File | Ownership and stable interfaces |
| --- | --- |
| `lib.rs` | Define `PrismBreaker { gameplay: Gameplay, visuals: Visuals, audio: FxAudio }`; initialize labels and save data; sample input; call deterministic gameplay update; dispatch returned events to `FxAudio` and `Visuals`; implement `ferripak::Game`, reset, `STATE_CAPACITY = 240`, `save_state`, and validated `load_state`; register with `ferripak::game!`. |
| `gameplay.rs` | Own `GameState`, `InputFrame`, `Gameplay`, `Paddle`, `Orb`, `Brick`, `Guardian`, `Wave`, `GameEvent`, and `RunRecord`. Provide `Gameplay::step(InputFrame) -> Vec<GameEvent>`, `Gameplay::encode_state() -> [u8; 240]`, and transactional `Gameplay::decode_state(&[u8]) -> Result<Gameplay, StateError>`. No raylib or audio imports. |
| `visuals.rs` | Own `Visuals`, `FxQuality`, `CameraMode`, GPU handles, particles, render targets, shaders, resize handling, HUD, and draw functions. Consume immutable gameplay snapshots and `GameEvent`s; never mutate score, physics, RNG, or persistence. |
| `fx_audio.rs` | Own `FxAudio`, `AudioEvent` mapping, deterministic event throttling, and sound scheduling through the current `ferripak::audio` API. Consume events; never decide collision results. Document the 48 kHz/mono-SDK constraint above. |

Keep the shared boundary intentionally small: `InputFrame` contains digital/analog movement, precision, one-frame action edges, camera-guide toggles, pause, and quality-cycle edges; `GameEvent` carries a stable kind, entity ID, world position, and gameplay value; `GameplaySnapshot` exposes read-only arena, paddle, orb, HUD, and state fields to visuals. A game event is emitted once at its authoritative transition and consumed by both visuals and audio. Gameplay uses a fixed seed and stable ID ordering; presentation randomness has its own saved seed and cannot influence rules.

Use `ferripak::save::read` / `write` only for the compact best-score record described above. Use the `Game` save-state hooks for the complete deterministic 240-byte payload. Release GPU resources on reset/load as appropriate without rebuilding the game or changing the gameplay PRNG.

## 6. QA Verification Contract

Provide a deterministic `qa-bot` feature in the game crate for headless verification. It starts a fresh run with fixed seed `0x5052_4953`, drives the same `InputFrame` path as a player, predicts the next intercept from the authoritative orb state, applies a bounded paddle correction, intentionally takes edge shots, and aims for Prism Cores. Its own PRNG seed and decision state are fixed; the bot must not read render output, wall clock, host randomness, or audio. QA mode must not write best-score SRAM.

The headless acceptance run is 1,800 frames (30 seconds at the 60 Hz simulation rate) with at least one active rally, ordinary and Prism Core hits, at least one split-orb interval, a combo transition, and a wave transition when reachable at the selected deterministic seed. Record the frame-indexed event stream and assert it is byte-for-byte identical across two runs; assert save/load at frames 300 and 900 yields the same remaining events and final state as an uninterrupted run. Keep QA diagnostics in logs, not gameplay pixels.

Build the bot-enabled WASM cartridge, then use `harness/headless.sh` (or `ferripak-headless` when available) for four separate 1,800-frame captures. Set the current Core Option to `rustro_quality=low`, `medium`, `high`, then `ultra` for each run; capture a screenshot after gameplay has become active, not from Title. Keep output files distinct, for example `.build/prism-breaker-low.ppm`, `...-medium.ppm`, `...-high.ppm`, and `...-ultra.ppm`. Confirm the HUD shows the requested tier in each image, the gameplay seed and input trace match, and no render-target or shader fallback occurred unnoticed. Also run a SELECT-cycle smoke test through all four tiers and verify that changing the Core Option re-synchronizes the preset.

Pass conditions:

1. A clean build succeeds for the Pi GLES2 target; Low renders and maintains the 60 fps target on the Pi 3 test host. Record actual measured frame time; do not claim a result from another host.
2. The 1,800-frame QA run and repeated seeded run produce the same gameplay event stream and final state.
3. Load/save validation covers valid v1 data, bad magic/version/length/CRC, NaN/infinity, out-of-range values, reserved-byte corruption, and all-zero PRNG rejection; every invalid load leaves the prior live state unchanged.
4. All four quality captures are separate, show active play, and match the requested tier. High visibly reflects the arena; Medium has quarter-resolution bloom; Ultra has chamfered showcase geometry and its lower camera. Low has no offscreen post-process path.
5. Controller checks cover D-pad/analog parity, deadzone, B precision, L/R movement, buffered launch, A pulse-catch hit/miss/auto-release, pause/resume, SELECT edge handling, and camera/guide toggles.
6. Audio checks cover every listed gameplay event through the available 48 kHz SDK path and ensure a 30-second run does not accumulate unbounded concurrent voices. Independent stereo panning and 44.1 kHz are not acceptance claims until the SDK/Core gains those capabilities.
7. Test on Raspberry Pi 3 Linux ARM64 as the implemented GLES2 target. macOS Apple Silicon remains experimental; successful bytecode or shader compilation is not proof of broad platform parity. Ultra is a desktop showcase, not a Pi 3 target.

Reference touchpoints reviewed for this specification: `games/snake-fx/src/lib.rs` for quality synchronization, tier composition, shader/post-FX structure, deterministic particles, and camera behavior; `sdk/src/lib.rs` for `Quality`, controller labels and input; `sdk/src/audio.rs` and `sdk/src/sys.rs` for the actual audio contract; `sdk/src/save.rs` for save RAM; `DEVELOPMENT.md` for the headless harness; and `memory/features/built-in-games.md` for current controls and platform-parity language.
