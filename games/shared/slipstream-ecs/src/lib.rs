//! Pure, deterministic Slipstream: Salt Relay race engine on Bevy ECS.
//!
//! Conventions match the original Playbit engine: world units on the ground plane (X, Y),
//! `angle` in radians with heading `(cos, sin)`, velocity in world units per second, and
//! `RACE_PACE = 2.0` converting displayed km/h to world-space top speed.

pub mod track;

use bevy_ecs::prelude::*;
use track::{
    GATE_STRIDE, PICKUP_STRIDE, Track, Vec2, point_segment, splitmix, wrap_angle,
};

pub use track::{Biome, Branch, hash, next_seed_for_biome, offset_path, road_edges};

pub type PilotId = u8;

pub const STEP: f32 = 1.0 / 60.0;
pub const RACE_PACE: f32 = 2.0;
pub const TURBO_SPEED: f32 = 1.2;
pub const KMH_PER_UNIT: f32 = 1.0 / RACE_PACE;
pub const PAD_RADIUS: f32 = 120.0;
pub const SHIP_RADIUS: f32 = 40.0;
pub const VEHICLE_SCALE: f32 = 360.0;

const MAX_RACERS: usize = 8;
const COUNTDOWN: f32 = 3.0;
const FINISH_WINDOW: f32 = 20.0;
const RESPAWN_DELAY: f32 = 3.0;
const RESPAWN_PROTECTION: f32 = 1.5;
const HIT_SLOW: f32 = 0.6;
const HIT_IMMUNITY: f32 = 1.6;
const BARRIER_DAMAGE: f32 = 10.0;
const SHIP_COLLISION_DAMAGE: f32 = 5.0;
const CRUISE_SPEED: f32 = 0.8;
const PAD_BOOST_FADE_SECONDS: f32 = 1.5;
const PAD_BOOST_SECONDS: f32 = 3.0 + PAD_BOOST_FADE_SECONDS;
const PICKUP_COOLDOWN: f32 = 8.0;
const MAX_PROJECTILES: usize = 64;

pub fn boost_strength(remaining: f32) -> f32 {
    (remaining / PAD_BOOST_FADE_SECONDS).clamp(0.0, 1.0)
}

fn boost_limit(vmax: f32, remaining: f32) -> f32 {
    vmax * (1.0 + (TURBO_SPEED - 1.0) * boost_strength(remaining))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShipDef {
    pub name: &'static str,
    pub provider: &'static str,
    pub acceleration: u8,
    pub defense: u8,
    pub weight: u8,
    /// `0xRRGGBB` accent color.
    pub color: u32,
}

const fn ship(
    name: &'static str,
    provider: &'static str,
    acceleration: u8,
    defense: u8,
    weight: u8,
    color: u32,
) -> ShipDef {
    ShipDef {
        name,
        provider,
        acceleration,
        defense,
        weight,
        color,
    }
}

pub const SHIPS: [ShipDef; 8] = [
    ship("Opus", "Anthropic", 3, 3, 3, 0xD97757),
    ship("Astra", "OpenAI", 5, 2, 2, 0x10A37F),
    ship("Inkling", "Thinking Machines Lab", 4, 1, 4, 0x8E5CF7),
    ship("Qwen", "Alibaba / Qwen", 1, 3, 5, 0x615CED),
    ship("GLM", "Z.ai / Zhipu", 5, 3, 1, 0x2D7FF9),
    ship("Gemini", "Google DeepMind", 2, 5, 2, 0x4285F4),
    ship("DeepSeek", "DeepSeek", 2, 4, 3, 0x4D6BFE),
    ship("Grok", "xAI", 4, 4, 1, 0xE5E5E5),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub speed: u16,
    pub laps: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            speed: 1000,
            laps: 3,
        }
    }
}

impl Settings {
    pub fn valid(&self) -> bool {
        matches!(self.speed, 600 | 800 | 1000) && (1..=9).contains(&self.laps)
    }

    pub fn or_default(self) -> Self {
        if self.valid() { self } else { Self::default() }
    }

    pub fn vmax(self) -> f32 {
        self.speed as f32 * RACE_PACE
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Input {
    /// Forward thrust (`0.0..=1.0`).
    pub throttle: f32,
    /// Airbrake / deceleration (`0.0..=1.0`).
    pub brake: f32,
    /// Steering input (`-1.0` full left .. `+1.0` full right).
    pub steer: f32,
    pub fire: bool,
}

impl Input {
    pub fn digital(accelerate: bool, brake: bool, left: bool, right: bool, fire: bool) -> Self {
        Self {
            throttle: if accelerate { 1.0 } else { 0.0 },
            brake: if brake { 1.0 } else { 0.0 },
            steer: right as i32 as f32 - left as i32 as f32,
            fire,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weapon {
    Seeker,
    Mine,
    Pulse,
}

impl Weapon {
    pub fn damage(self) -> f32 {
        match self {
            Weapon::Seeker => 30.0,
            Weapon::Mine => 35.0,
            Weapon::Pulse => 15.0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Weapon::Seeker => "SEEKER",
            Weapon::Mine => "MINE",
            Weapon::Pulse => "PULSE",
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Weapon::Seeker => 0xFF6B4A,
            Weapon::Mine => 0xFFC233,
            Weapon::Pulse => 0x4AD8FF,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RacePhase {
    Countdown,
    Racing,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    CountdownTick(u8),
    Go,
    Boost,
    Pickup(Weapon),
    Fire(Weapon),
    Hit,
    Destroyed,
    Respawned,
    LapComplete(u8),
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RaceEvent {
    pub pilot: PilotId,
    pub kind: EventKind,
}

// Bevy ECS components ----------------------------------------------------------------------------

#[derive(Component, Clone, Copy, Debug)]
pub struct Pilot {
    pub id: PilotId,
    pub ship: usize,
    pub is_local: bool,
    /// Lateral lane offset (-0.28..0.28 of road width) and pace multiplier for AI rivals.
    pub ai_lane: f32,
    pub ai_skill: f32,
    /// Whether this AI takes alternate fork branches when available.
    pub ai_prefers_branch: bool,
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Pose {
    pub position: Vec2,
    pub angle: f32,
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Velocity {
    pub linear: Vec2,
    pub turn_rate: f32,
    pub boost: f32,
    pub slow: f32,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Hull {
    pub hp: f32,
    pub respawn: f32,
    pub protection: f32,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Progress {
    pub lap: u8,
    pub next_checkpoint: usize,
    pub last_safe: usize,
    pub finish_time: Option<f32>,
    pub dnf: bool,
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Loadout {
    pub weapon: Option<Weapon>,
    pub fire_held: bool,
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct PilotInput(pub Input);

#[derive(Component, Clone, Copy, Debug)]
pub struct PickupNode {
    pub position: Vec2,
    pub cooldown: f32,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct ProjectileNode {
    pub position: Vec2,
    pub angle: f32,
    pub weapon: Weapon,
    pub owner: PilotId,
    pub target: Option<PilotId>,
    pub life: f32,
    pub arm: f32,
}

// Bevy ECS resources -----------------------------------------------------------------------------

#[derive(Resource)]
pub struct TrackRes {
    pub track: Track,
    pub boost_pads: Vec<Vec2>,
}

#[derive(Resource, Clone, Copy)]
pub struct RaceSettings(pub Settings);

#[derive(Resource)]
pub struct RaceClock {
    pub phase: RacePhase,
    pub countdown: f32,
    pub elapsed: f32,
    pub tick: u64,
    pub finish_deadline: Option<f32>,
    pub message: String,
    pub rng: u64,
}

#[derive(Resource, Default)]
pub struct RaceEvents(pub Vec<RaceEvent>);

#[derive(Resource, Default, Clone, Copy)]
pub struct LocalInput(pub Input);

// Read-only snapshots for renderers --------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct RacerView {
    pub id: PilotId,
    pub ship: usize,
    pub is_local: bool,
    pub position: Vec2,
    pub velocity: Vec2,
    pub angle: f32,
    pub turn_rate: f32,
    pub boost: f32,
    pub hull: f32,
    pub lap: u8,
    pub next_checkpoint: usize,
    pub weapon: Option<Weapon>,
    pub respawn: f32,
    pub protection: f32,
    pub finish_time: Option<f32>,
    pub dnf: bool,
    pub progress_score: f64,
}

impl RacerView {
    /// Camera heading sits between the ship's nose and travel direction, exposing sideways drift.
    pub fn chase_heading(&self) -> f32 {
        let forward = Vec2::from_angle(self.angle);
        let forward_speed = forward.dot(self.velocity);
        let slip = forward.cross(self.velocity).atan2(forward_speed);
        let moving = (forward_speed / 200.0).clamp(0.0, 1.0);
        self.angle + (slip * 0.65 * moving).clamp(-0.24, 0.24)
    }

    /// Visual hull roll angle in radians into corners.
    pub fn bank_angle(&self) -> f32 {
        (self.turn_rate * 0.25).clamp(-0.32, 0.32)
            * (self.velocity.len() / (300.0 * RACE_PACE)).clamp(0.0, 1.0)
    }

    pub fn kmh(&self) -> u32 {
        (self.velocity.len() * KMH_PER_UNIT).clamp(0.0, 9999.0) as u32
    }
}

pub struct RaceSnapshot {
    pub settings: Settings,
    pub phase: RacePhase,
    pub countdown: f32,
    pub elapsed: f32,
    pub tick: u64,
    pub message: String,
    pub racers: Vec<RacerView>,
    pub standings: Vec<usize>,
    pub pickups: Vec<PickupNode>,
    pub projectiles: Vec<ProjectileNode>,
    pub events: Vec<RaceEvent>,
}

// ECS Systems ------------------------------------------------------------------------------------

fn apply_local_input_system(
    local: Res<LocalInput>,
    mut racers: Query<(&Pilot, &mut PilotInput)>,
) {
    for (pilot, mut input) in &mut racers {
        if pilot.is_local {
            input.0 = local.0;
        }
    }
}

/// Drives AI rivals smoothly along the circuit and forks, managing corners, boost pads and weapons.
fn ai_driver_system(
    clock: Res<RaceClock>,
    track_res: Res<TrackRes>,
    settings: Res<RaceSettings>,
    mut racers: Query<(&Pilot, &Pose, &Velocity, &Hull, &Progress, &Loadout, &mut PilotInput)>,
) {
    if clock.phase != RacePhase::Racing {
        for (pilot, _, _, _, _, _, mut input) in &mut racers {
            if !pilot.is_local {
                input.0 = Input::default();
            }
        }
        return;
    }

    let targets: Vec<(PilotId, Vec2, bool)> = racers
        .iter()
        .map(|(p, pose, _, hull, prog, _, _)| {
            (
                p.id,
                pose.position,
                hull.respawn <= 0.0 && prog.finish_time.is_none() && !prog.dnf,
            )
        })
        .collect();

    let track = &track_res.track;
    let n = track.points.len();
    let vmax = settings.0.vmax();

    for (pilot, pose, vel, hull, prog, loadout, mut input) in &mut racers {
        if pilot.is_local {
            continue;
        }
        if hull.respawn > 0.0 || prog.finish_time.is_some() || prog.dnf {
            input.0 = Input {
                brake: 1.0,
                ..Input::default()
            };
            continue;
        }

        let (_, _, seg) = track.nearest(pose.position);
        let speed_ratio = (vel.linear.len() / vmax).clamp(0.0, 1.2);
        let lookahead = 2 + (speed_ratio * 2.5) as usize;
        let sample_idx = (seg + lookahead) % n;

        // Follow an alternate branch if the AI prefers it and is inside or entering its span.
        let mut target_pt = track.points[sample_idx];
        let mut dir = (track.points[(sample_idx + 1) % n] - track.points[(sample_idx + n - 1) % n]).norm();
        if pilot.ai_prefers_branch {
            for branch in &track.branches {
                let end = branch.start + branch.points.len() - 1;
                if sample_idx >= branch.start && sample_idx <= end {
                    let bi = sample_idx - branch.start;
                    target_pt = branch.points[bi];
                    let prev_b = branch.points[bi.saturating_sub(1)];
                    let next_b = branch.points[(bi + 1).min(branch.points.len() - 1)];
                    dir = (next_b - prev_b).norm();
                    break;
                }
            }
        }
        let lateral = Vec2::new(-dir.y, dir.x);
        let mut aim = target_pt + lateral * (pilot.ai_lane * track.width);

        // Nudge toward a nearby boost pad ahead if it's close to our line.
        let fwd = Vec2::from_angle(pose.angle);
        for &pad in &track_res.boost_pads {
            let d = pad - pose.position;
            let dist = d.len();
            if dist > 60.0 && dist < 850.0 && fwd.dot(d) / dist > 0.85 {
                aim = pad;
                break;
            }
        }

        let to_aim = (aim - pose.position).norm();
        let desired_angle = to_aim.y.atan2(to_aim.x);
        let diff = wrap_angle(desired_angle - pose.angle);
        let predicted_diff = wrap_angle(diff - vel.turn_rate * 0.16);

        let left = predicted_diff < -0.04;
        let right = predicted_diff > 0.04;

        // Detect sharp upcoming corners so AI modulates thrust cleanly.
        let far_a = (track.points[(seg + 3) % n] - track.points[(seg + 1) % n]).norm();
        let far_b = (track.points[(seg + 6) % n] - track.points[(seg + 4) % n]).norm();
        let corner_sharpness = 1.0 - far_a.dot(far_b).clamp(-1.0, 1.0);
        let brake = corner_sharpness > 0.35 && speed_ratio > 0.72;
        let throttle_cap = pilot.ai_skill;
        let accelerate = !brake && (speed_ratio < throttle_cap || vel.boost > 0.0);

        // Fire held weapons opportunistically when a rival is in effective range.
        let mut fire = false;
        if let Some(weapon) = loadout.weapon {
            match weapon {
                Weapon::Seeker => {
                    fire = targets.iter().any(|&(tid, tpos, alive)| {
                        if tid == pilot.id || !alive {
                            return false;
                        }
                        let d = tpos - pose.position;
                        let dist = d.len();
                        dist > 120.0 && dist < 2400.0 && fwd.dot(d) / dist > 0.93
                    });
                }
                Weapon::Pulse => {
                    fire = targets.iter().any(|&(tid, tpos, alive)| {
                        if tid == pilot.id || !alive {
                            return false;
                        }
                        let d = tpos - pose.position;
                        let dist = d.len();
                        dist < 620.0 && (dist < SHIP_RADIUS * 2.0 || fwd.dot(d) / dist > 0.85)
                    });
                }
                Weapon::Mine => {
                    fire = targets.iter().any(|&(tid, tpos, alive)| {
                        if tid == pilot.id || !alive {
                            return false;
                        }
                        let d = tpos - pose.position;
                        let dist = d.len();
                        dist > 100.0 && dist < 900.0 && fwd.dot(d) / dist < -0.6
                    });
                }
            }
        }

        input.0 = Input::digital(accelerate, brake, left, right, fire);
    }
}

fn clock_and_countdown_system(mut clock: ResMut<RaceClock>, mut events: ResMut<RaceEvents>) {
    events.0.clear();
    if clock.phase == RacePhase::Finished {
        return;
    }
    clock.tick += 1;
    if clock.phase == RacePhase::Countdown {
        let prev_sec = clock.countdown.ceil() as u8;
        clock.countdown -= STEP;
        if clock.countdown <= 0.0 {
            clock.countdown = 0.0;
            clock.phase = RacePhase::Racing;
            clock.message = "GO!".into();
            events.0.push(RaceEvent {
                pilot: 0,
                kind: EventKind::Go,
            });
        } else {
            let now_sec = clock.countdown.ceil() as u8;
            if now_sec != prev_sec || clock.tick == 1 {
                events.0.push(RaceEvent {
                    pilot: 0,
                    kind: EventKind::CountdownTick(now_sec),
                });
            }
        }
        return;
    }
    clock.elapsed += STEP;
    if clock.elapsed > 2.0 && clock.message == "GO!" {
        clock.message.clear();
    }
}

fn move_racers_system(
    mut clock: ResMut<RaceClock>,
    track_res: Res<TrackRes>,
    settings: Res<RaceSettings>,
    mut events: ResMut<RaceEvents>,
    mut racers: Query<(
        &Pilot,
        &PilotInput,
        &mut Pose,
        &mut Velocity,
        &mut Hull,
        &mut Progress,
        &mut Loadout,
    )>,
) {
    if clock.phase != RacePhase::Racing {
        return;
    }
    let vmax = settings.0.vmax();
    let laps = settings.0.laps;
    let elapsed = clock.elapsed;
    let track = &track_res.track;
    let pads = &track_res.boost_pads;

    for (pilot, p_input, mut pose, mut vel, mut hull, mut prog, mut loadout) in &mut racers {
        hull.protection = (hull.protection - STEP).max(0.0);
        vel.slow = (vel.slow - STEP).max(0.0);
        vel.boost = (vel.boost - STEP).max(0.0);

        if hull.respawn > 0.0 {
            hull.respawn -= STEP;
            if hull.respawn <= 0.0 {
                respawn_racer(track, &mut pose, &mut vel, &mut hull, &prog);
                events.0.push(RaceEvent {
                    pilot: pilot.id,
                    kind: EventKind::Respawned,
                });
            }
            continue;
        }

        let finished = prog.finish_time.is_some();
        if finished || prog.dnf {
            vel.boost = 0.0;
        }
        let input = if finished || prog.dnf {
            Input {
                brake: 1.0,
                ..Input::default()
            }
        } else {
            p_input.0
        };

        let def = SHIPS[pilot.ship];
        let accel = def.acceleration as f32;
        let weight = def.weight as f32;
        let turn = input.steer.clamp(-1.0, 1.0);
        let throttle = input.throttle.clamp(0.0, 1.0);
        let brake = input.brake.clamp(0.0, 1.0);
        let authority = (vel.linear.len() / (200.0 * RACE_PACE)).clamp(0.3, 1.0);
        let forward = Vec2::from_angle(pose.angle);
        let slip = forward
            .cross(vel.linear)
            .atan2(forward.dot(vel.linear))
            .abs();
        let torque = turn * (8.4 - 0.65 * (weight - 1.0)) * authority / (1.0 + slip * 2.0);
        let resistance = vel.turn_rate * (4.0 + 1.5 * vel.turn_rate.abs());
        vel.turn_rate += (torque - resistance) * STEP;
        pose.angle = wrap_angle(pose.angle + vel.turn_rate * STEP);

        let fwd = Vec2::from_angle(pose.angle);
        let mut v = vel.linear;
        let on_pad = pads.iter().any(|&p| (p - pose.position).len() < PAD_RADIUS);

        if throttle > 0.01 {
            let thrust = if v.len() < vmax * CRUISE_SPEED {
                vmax / (1.1 + 0.16 * (5.0 - accel))
            } else {
                let speed = (v.len() / vmax).min(1.0);
                let premium = ((speed - CRUISE_SPEED) / (1.0 - CRUISE_SPEED)).clamp(0.0, 1.0);
                vmax * (0.1 * speed + 0.018 * (1.0 - premium * 0.7))
                    * (1.0 - vel.turn_rate.abs() * 6.0 - slip * 4.0).clamp(0.0, 1.0)
            };
            v = v + fwd * (thrust * throttle * STEP);
        }
        let sideways = v - fwd * v.dot(fwd);
        v = v - sideways * (1.0 - (-(6.0 - 0.7 * (weight - 1.0)) * STEP).exp());
        if brake > 0.01 {
            v = v * (-(4.2 - 0.5 * weight) * brake * STEP).exp();
        }
        v = v * (-(0.1 + vel.turn_rate.powi(2) * 0.24) * STEP).exp();
        vel.linear = v;
        let braking = brake > 0.15;
        apply_boost(&mut vel, pose.angle, vmax, braking);

        let prev = pose.position;
        pose.position = prev + vel.linear * STEP;
        if constrain(track, &mut pose, &mut vel, vmax)
            && let Some(destroyed) = apply_damage(pilot.ship, &mut hull, &mut vel, &mut loadout, &prog, BARRIER_DAMAGE)
        {
            events.0.push(RaceEvent {
                pilot: pilot.id,
                kind: if destroyed { EventKind::Destroyed } else { EventKind::Hit },
            });
        }

        if finished || prog.dnf || hull.respawn > 0.0 {
            continue;
        }
        if !on_pad
            && pads
                .iter()
                .any(|&p| point_segment(p, prev, pose.position).1 < PAD_RADIUS)
        {
            vel.boost = PAD_BOOST_SECONDS;
            apply_boost(&mut vel, pose.angle, vmax, braking);
            events.0.push(RaceEvent {
                pilot: pilot.id,
                kind: EventKind::Boost,
            });
        }

        let crossing = track.gates(prog.next_checkpoint).find_map(|(gp, gt)| {
            let s0 = (prev - gp).dot(gt);
            let s1 = (pose.position - gp).dot(gt);
            let lateral = (pose.position - gp).cross(gt).abs();
            (s0 < 0.0 && s1 >= 0.0 && lateral <= track.width * 0.75).then(|| s1 / (s1 - s0))
        });
        if let Some(frac) = crossing {
            let crossed = prog.next_checkpoint;
            prog.last_safe = crossed;
            if crossed == 0 {
                prog.lap += 1;
                prog.next_checkpoint = 1;
                if prog.lap >= laps {
                    let t = (elapsed - STEP * frac).max(0.0);
                    prog.finish_time = Some(t);
                    events.0.push(RaceEvent {
                        pilot: pilot.id,
                        kind: EventKind::Finished,
                    });
                    if clock.finish_deadline.is_none() {
                        clock.finish_deadline = Some(t + FINISH_WINDOW);
                        clock.message = "FINISH WINDOW OPEN".into();
                    }
                } else {
                    events.0.push(RaceEvent {
                        pilot: pilot.id,
                        kind: EventKind::LapComplete(prog.lap),
                    });
                }
            } else {
                prog.next_checkpoint = (crossed + 1) % track.gate_count();
            }
        }
    }
}

fn collide_ships_system(
    clock: Res<RaceClock>,
    track_res: Res<TrackRes>,
    settings: Res<RaceSettings>,
    mut events: ResMut<RaceEvents>,
    mut racers: Query<(&Pilot, &mut Pose, &mut Velocity, &mut Hull, &Progress, &mut Loadout)>,
) {
    if clock.phase != RacePhase::Racing {
        return;
    }
    let vmax = settings.0.vmax();
    let track = &track_res.track;
    let mut combos = racers.iter_combinations_mut();
    while let Some([mut a, mut b]) = combos.fetch_next() {
        if a.3.respawn > 0.0 || b.3.respawn > 0.0 {
            continue;
        }
        let delta = b.1.position - a.1.position;
        let dist = delta.len();
        if dist >= SHIP_RADIUS * 2.0 {
            continue;
        }
        let normal = if dist > 1e-3 {
            delta * (1.0 / dist)
        } else {
            Vec2::new(1.0, 0.0)
        };
        let ma = 1.0 + 0.6 * (SHIPS[a.0.ship].weight as f32 - 1.0);
        let mb = 1.0 + 0.6 * (SHIPS[b.0.ship].weight as f32 - 1.0);
        let push = SHIP_RADIUS * 2.0 - dist;
        let closing = (a.2.linear - b.2.linear).dot(normal);
        let impulse = if closing > 0.0 {
            1.4 * closing / (1.0 / ma + 1.0 / mb)
        } else {
            0.0
        };
        a.1.position = a.1.position - normal * (push * mb / (ma + mb));
        b.1.position = b.1.position + normal * (push * ma / (ma + mb));
        a.2.linear = a.2.linear - normal * (impulse / ma);
        b.2.linear = b.2.linear + normal * (impulse / mb);

        for item in [&mut a, &mut b] {
            if constrain(track, &mut item.1, &mut item.2, vmax)
                && let Some(destroyed) =
                    apply_damage(item.0.ship, &mut item.3, &mut item.2, &mut item.5, item.4, BARRIER_DAMAGE)
            {
                events.0.push(RaceEvent {
                    pilot: item.0.id,
                    kind: if destroyed { EventKind::Destroyed } else { EventKind::Hit },
                });
            }
            if closing > 0.0
                && let Some(destroyed) = apply_damage(
                    item.0.ship,
                    &mut item.3,
                    &mut item.2,
                    &mut item.5,
                    item.4,
                    SHIP_COLLISION_DAMAGE,
                )
            {
                events.0.push(RaceEvent {
                    pilot: item.0.id,
                    kind: if destroyed { EventKind::Destroyed } else { EventKind::Hit },
                });
            }
        }
    }
}

fn fire_weapons_system(
    mut commands: Commands,
    clock: Res<RaceClock>,
    track_res: Res<TrackRes>,
    mut events: ResMut<RaceEvents>,
    projectiles: Query<Entity, With<ProjectileNode>>,
    mut racers: Query<(&Pilot, &PilotInput, &Pose, &mut Velocity, &mut Hull, &Progress, &mut Loadout)>,
) {
    if clock.phase != RacePhase::Racing {
        return;
    }
    let snapshot: Vec<(PilotId, Vec2, bool)> = racers
        .iter()
        .map(|(p, _, pose, _, hull, prog, _)| (p.id, pose.position, can_be_targeted(hull, prog)))
        .collect();

    let mut pulse_hits: Vec<(PilotId, f32)> = Vec::new();
    let mut spawned: Vec<ProjectileNode> = Vec::new();

    for (pilot, input, pose, _, hull, prog, mut loadout) in &mut racers {
        let pressed = input.0.fire;
        let rising = pressed && !loadout.fire_held;
        loadout.fire_held = pressed;
        let Some(weapon) = loadout.weapon else {
            continue;
        };
        if !rising || !can_be_targeted(&hull, prog) {
            continue;
        }
        let fwd = Vec2::from_angle(pose.angle);
        match weapon {
            Weapon::Seeker => {
                let target = snapshot
                    .iter()
                    .filter(|&&(tid, tpos, alive)| {
                        if tid == pilot.id || !alive {
                            return false;
                        }
                        let d = tpos - pose.position;
                        let dist = d.len();
                        dist > 1.0
                            && dist < 4000.0
                            && fwd.dot(d) / dist > 0.9
                            && clear_line(&track_res.track, pose.position, tpos)
                    })
                    .min_by(|&&(_, a, _), &&(_, b, _)| {
                        (a - pose.position).len().total_cmp(&(b - pose.position).len())
                    })
                    .map(|&(tid, _, _)| tid);
                spawned.push(ProjectileNode {
                    position: pose.position + fwd * (SHIP_RADIUS + 10.0),
                    angle: pose.angle,
                    weapon,
                    owner: pilot.id,
                    target,
                    life: 5.0,
                    arm: 0.0,
                });
            }
            Weapon::Mine => {
                spawned.push(ProjectileNode {
                    position: pose.position - fwd * (SHIP_RADIUS + 30.0),
                    angle: pose.angle,
                    weapon,
                    owner: pilot.id,
                    target: None,
                    life: 40.0,
                    arm: 0.4,
                });
            }
            Weapon::Pulse => {
                spawned.push(ProjectileNode {
                    position: pose.position,
                    angle: pose.angle,
                    weapon,
                    owner: pilot.id,
                    target: None,
                    life: 0.25,
                    arm: 0.0,
                });
                for &(tid, tpos, alive) in &snapshot {
                    if tid == pilot.id || !alive {
                        continue;
                    }
                    let d = tpos - pose.position;
                    let dist = d.len();
                    if dist < 700.0 && (dist < SHIP_RADIUS * 2.0 || fwd.dot(d) / dist > 0.825) {
                        pulse_hits.push((tid, weapon.damage()));
                    }
                }
            }
        }
        loadout.weapon = None;
        events.0.push(RaceEvent {
            pilot: pilot.id,
            kind: EventKind::Fire(weapon),
        });
    }

    for (tid, dmg) in pulse_hits {
        for (pilot, _, _, mut vel, mut hull, prog, mut loadout) in &mut racers {
            if pilot.id == tid
                && let Some(destroyed) =
                    apply_damage(pilot.ship, &mut hull, &mut vel, &mut loadout, prog, dmg)
            {
                events.0.push(RaceEvent {
                    pilot: pilot.id,
                    kind: if destroyed { EventKind::Destroyed } else { EventKind::Hit },
                });
            }
        }
    }

    let existing: Vec<Entity> = projectiles.iter().collect();
    let excess = (existing.len() + spawned.len()).saturating_sub(MAX_PROJECTILES);
    for entity in existing.into_iter().take(excess) {
        commands.entity(entity).despawn();
    }
    for proj in spawned {
        commands.spawn(proj);
    }
}

fn step_projectiles_system(
    mut commands: Commands,
    clock: Res<RaceClock>,
    track_res: Res<TrackRes>,
    settings: Res<RaceSettings>,
    mut events: ResMut<RaceEvents>,
    mut projectiles: Query<(Entity, &mut ProjectileNode)>,
    mut racers: Query<(&Pilot, &Pose, &mut Velocity, &mut Hull, &Progress, &mut Loadout)>,
) {
    if clock.phase != RacePhase::Racing {
        return;
    }
    let speed = (settings.0.vmax() * 1.5).max(500.0);
    let track = &track_res.track;

    for (entity, mut p) in &mut projectiles {
        p.life -= STEP;
        p.arm = (p.arm - STEP).max(0.0);
        if p.life <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        match p.weapon {
            Weapon::Pulse => {}
            Weapon::Mine => {
                if p.arm <= 0.0 {
                    let mut hit_id = None;
                    for (pilot, pose, mut vel, mut hull, prog, mut loadout) in &mut racers {
                        if pilot.id != p.owner
                            && (pose.position - p.position).len() < SHIP_RADIUS + 15.0
                            && let Some(destroyed) = apply_damage(
                                pilot.ship,
                                &mut hull,
                                &mut vel,
                                &mut loadout,
                                prog,
                                p.weapon.damage(),
                            )
                        {
                            hit_id = Some((pilot.id, destroyed));
                            break;
                        }
                    }
                    if let Some((pid, destroyed)) = hit_id {
                        events.0.push(RaceEvent {
                            pilot: pid,
                            kind: if destroyed { EventKind::Destroyed } else { EventKind::Hit },
                        });
                        commands.entity(entity).despawn();
                    }
                }
            }
            Weapon::Seeker => {
                if let Some(target_id) = p.target
                    && let Some((_, tpose, _, thull, tprog, _)) =
                        racers.iter().find(|(pl, ..)| pl.id == target_id)
                    && can_be_targeted(thull, tprog)
                {
                    let want = (tpose.position - p.position).norm();
                    let diff = wrap_angle(want.y.atan2(want.x) - p.angle);
                    p.angle = wrap_angle(p.angle + diff.clamp(-3.0 * STEP, 3.0 * STEP));
                }
                p.position = p.position + Vec2::from_angle(p.angle) * (speed * STEP);
                if track.nearest(p.position).1 > track.width * 0.5 + 20.0 {
                    commands.entity(entity).despawn();
                    continue;
                }
                let mut hit_id = None;
                for (pilot, pose, mut vel, mut hull, prog, mut loadout) in &mut racers {
                    if pilot.id != p.owner
                        && can_be_targeted(&hull, prog)
                        && (pose.position - p.position).len() < SHIP_RADIUS + 20.0
                    {
                        if let Some(destroyed) = apply_damage(
                            pilot.ship,
                            &mut hull,
                            &mut vel,
                            &mut loadout,
                            prog,
                            p.weapon.damage(),
                        ) {
                            hit_id = Some((pilot.id, Some(destroyed)));
                        } else {
                            hit_id = Some((pilot.id, None));
                        }
                        break;
                    }
                }
                if let Some((pid, damaged)) = hit_id {
                    if let Some(destroyed) = damaged {
                        events.0.push(RaceEvent {
                            pilot: pid,
                            kind: if destroyed { EventKind::Destroyed } else { EventKind::Hit },
                        });
                    }
                    commands.entity(entity).despawn();
                }
            }
        }
    }
}

fn collect_pickups_system(
    mut clock: ResMut<RaceClock>,
    mut events: ResMut<RaceEvents>,
    mut pickups: Query<&mut PickupNode>,
    mut racers: Query<(&Pilot, &Pose, &Hull, &Progress, &mut Loadout)>,
) {
    if clock.phase != RacePhase::Racing {
        return;
    }
    for mut pickup in &mut pickups {
        pickup.cooldown = (pickup.cooldown - STEP).max(0.0);
        if pickup.cooldown > 0.0 {
            continue;
        }
        let pos = pickup.position;
        for (pilot, pose, hull, prog, mut loadout) in &mut racers {
            if can_be_targeted(hull, prog)
                && loadout.weapon.is_none()
                && (pose.position - pos).len() < SHIP_RADIUS + 30.0
            {
                let weapon = match splitmix(&mut clock.rng) % 3 {
                    0 => Weapon::Seeker,
                    1 => Weapon::Mine,
                    _ => Weapon::Pulse,
                };
                loadout.weapon = Some(weapon);
                pickup.cooldown = PICKUP_COOLDOWN;
                events.0.push(RaceEvent {
                    pilot: pilot.id,
                    kind: EventKind::Pickup(weapon),
                });
                break;
            }
        }
    }
}

fn check_finish_system(
    mut clock: ResMut<RaceClock>,
    track_res: Res<TrackRes>,
    mut racers: Query<(&mut Pose, &mut Velocity, &mut Hull, &mut Progress)>,
) {
    if clock.phase == RacePhase::Finished {
        return;
    }
    for (mut pose, mut vel, mut hull, prog) in &mut racers {
        if !pose.position.is_finite()
            || !vel.linear.is_finite()
            || !pose.angle.is_finite()
            || !vel.turn_rate.is_finite()
            || !vel.boost.is_finite()
            || !hull.hp.is_finite()
        {
            respawn_racer(&track_res.track, &mut pose, &mut vel, &mut hull, &prog);
        }
        hull.hp = hull.hp.clamp(0.0, 100.0);
    }
    if let Some(deadline) = clock.finish_deadline
        && clock.elapsed >= deadline
    {
        for (_, _, _, mut prog) in &mut racers {
            if prog.finish_time.is_none() {
                prog.dnf = true;
            }
        }
    }
    if racers.iter().all(|(_, _, _, prog)| prog.finish_time.is_some() || prog.dnf) {
        clock.phase = RacePhase::Finished;
        clock.message = "RACE FINISHED".into();
    }
}

// Physics helpers --------------------------------------------------------------------------------

fn can_be_targeted(hull: &Hull, prog: &Progress) -> bool {
    hull.respawn <= 0.0 && prog.finish_time.is_none() && !prog.dnf
}

fn clear_line(track: &Track, a: Vec2, b: Vec2) -> bool {
    (1..=8).all(|k| track.nearest(a + (b - a) * (k as f32 / 8.0)).1 <= track.width * 0.5)
}

fn apply_boost(vel: &mut Velocity, angle: f32, vmax: f32, braking: bool) {
    if vel.boost > 0.0 && !braking && vel.slow <= 0.0 {
        let target = boost_limit(vmax, vel.boost);
        let speed = vel.linear.len();
        if speed < target {
            let direction = if speed > 0.001 {
                vel.linear * (1.0 / speed)
            } else {
                Vec2::from_angle(angle)
            };
            vel.linear = direction * target;
        }
    }
}

fn constrain(track: &Track, pose: &mut Pose, vel: &mut Velocity, vmax: f32) -> bool {
    let mut impact = false;
    let limit = track.width * 0.5 - SHIP_RADIUS;
    let (near, dist, _) = track.nearest(pose.position);
    if dist > limit {
        let outward = if dist > 1e-3 {
            (pose.position - near) * (1.0 / dist)
        } else {
            Vec2::new(1.0, 0.0)
        };
        pose.position = near + outward * limit;
        let vn = vel.linear.dot(outward);
        if vn > 0.0 {
            impact = true;
            vel.linear = (vel.linear - outward * (vn * 1.2)) * 0.97;
        }
    }
    let cap = if vel.slow > 0.0 {
        vmax * 0.75
    } else {
        boost_limit(vmax, vel.boost)
    };
    let speed = vel.linear.len();
    if speed > cap {
        vel.linear = vel.linear * (cap / speed);
    }
    impact
}

/// Applies defense-mitigated damage. Returns `Some(destroyed)` if damage took effect.
fn apply_damage(
    ship: usize,
    hull: &mut Hull,
    vel: &mut Velocity,
    loadout: &mut Loadout,
    prog: &Progress,
    base: f32,
) -> Option<bool> {
    if !can_be_targeted(hull, prog) || hull.protection > 0.0 {
        return None;
    }
    let reduction = 0.1 * (SHIPS[ship].defense as f32 - 1.0);
    hull.hp -= base * (1.0 - reduction);
    hull.protection = HIT_IMMUNITY;
    vel.slow = HIT_SLOW;
    vel.linear = vel.linear * 0.75;
    if hull.hp <= 0.0 {
        hull.hp = 0.0;
        hull.respawn = RESPAWN_DELAY;
        loadout.weapon = None;
        vel.linear = Vec2::default();
        vel.boost = 0.0;
        Some(true)
    } else {
        Some(false)
    }
}

fn respawn_racer(
    track: &Track,
    pose: &mut Pose,
    vel: &mut Velocity,
    hull: &mut Hull,
    prog: &Progress,
) {
    let (pos, dir) = track
        .gates(prog.last_safe)
        .min_by(|&(a, _), &(b, _)| (a - pose.position).len().total_cmp(&(b - pose.position).len()))
        .expect("every checkpoint has a main-route gate");
    pose.position = pos;
    pose.angle = dir.y.atan2(dir.x);
    vel.linear = Vec2::default();
    vel.turn_rate = 0.0;
    vel.boost = 0.0;
    vel.slow = 0.0;
    hull.hp = 100.0;
    hull.respawn = 0.0;
    hull.protection = RESPAWN_PROTECTION;
}

fn spawn_pose(track: &Track, slot: usize) -> (Vec2, f32) {
    let (center, dir) = track.pose_behind_start(150.0 + (slot / 2) as f32 * 220.0);
    let side = if slot.is_multiple_of(2) { -1.0 } else { 1.0 };
    let normal = Vec2::new(-dir.y, dir.x);
    (
        center + normal * (side * track.width * 0.2),
        dir.y.atan2(dir.x),
    )
}

fn racer_progress(track: &Track, pos: Vec2, prog: &Progress) -> f64 {
    let gates = track.gate_count();
    let next = if prog.next_checkpoint == 0 {
        gates
    } else {
        prog.next_checkpoint
    };
    let dist = track
        .gates(prog.next_checkpoint)
        .map(|(point, _)| (point - pos).len())
        .fold(f32::INFINITY, f32::min) as f64;
    (prog.lap as f64 * gates as f64 + next as f64) * 100_000.0 - dist
}

// Public ECS World driver ------------------------------------------------------------------------

pub struct RaceWorld {
    pub world: World,
    schedule: Schedule,
    racers_q: QueryState<(
        &'static Pilot,
        &'static Pose,
        &'static Velocity,
        &'static Hull,
        &'static Progress,
        &'static Loadout,
    )>,
    pickups_q: QueryState<&'static PickupNode>,
    projectiles_q: QueryState<&'static ProjectileNode>,
}

impl RaceWorld {
    /// Creates a new race on `seed` with the local pilot plus `ai_count` AI rivals (total <= 8).
    pub fn new(seed: u64, settings: Settings, local_ship: usize, ai_count: usize) -> Self {
        let settings = settings.or_default();
        let track = Track::generate(seed);
        let boost_pads = track.boost_pads();
        let mut rng = seed ^ 0xA5A5_5A5A_1234_8765;

        let local_ship = local_ship % SHIPS.len();
        let total = (1 + ai_count).min(MAX_RACERS);

        // Pick distinct ships for AI rivals so the whole fleet races together.
        let mut grid_ships = vec![local_ship];
        for offset in 1..SHIPS.len() {
            if grid_ships.len() == total {
                break;
            }
            grid_ships.push((local_ship + offset) % SHIPS.len());
        }

        let mut world = World::new();

        // Place the local pilot near the back/middle when racing a full pack for instant action,
        // or slot 0 in solo practice.
        for (slot, &ship) in grid_ships.iter().enumerate() {
            let is_local = slot == 0;
            let grid_slot = if total > 1 {
                if is_local { total - 1 } else { slot - 1 }
            } else {
                0
            };
            let (position, angle) = spawn_pose(&track, grid_slot);
            let lane_spread = ((slot as f32 / total.max(1) as f32) - 0.5) * 0.45;
            let ai_skill = 0.85 + (slot as f32 / MAX_RACERS as f32) * 0.13;
            world.spawn((
                Pilot {
                    id: (slot + 1) as PilotId,
                    ship,
                    is_local,
                    ai_lane: lane_spread,
                    ai_skill,
                    ai_prefers_branch: (splitmix(&mut rng) & 1) == 1,
                },
                Pose { position, angle },
                Velocity::default(),
                Hull {
                    hp: 100.0,
                    respawn: 0.0,
                    protection: 0.0,
                },
                Progress {
                    lap: 0,
                    next_checkpoint: 1,
                    last_safe: 0,
                    finish_time: None,
                    dnf: false,
                },
                Loadout::default(),
                PilotInput::default(),
            ));
        }

        let gates = track.gate_count();
        for i in 0..gates.div_ceil(PICKUP_STRIDE / GATE_STRIDE) {
            let idx = (i * PICKUP_STRIDE + GATE_STRIDE) % track.points.len();
            let n = track.points.len();
            let dir = (track.points[(idx + 1) % n] - track.points[(idx + n - 1) % n]).norm();
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            world.spawn(PickupNode {
                position: track.points[idx]
                    + Vec2::new(-dir.y, dir.x) * (side * track.width * 0.2),
                cooldown: 0.0,
            });
        }
        for branch in &track.branches {
            world.spawn(PickupNode {
                position: branch.points[branch.points.len() / 2],
                cooldown: 0.0,
            });
        }

        world.insert_resource(TrackRes { track, boost_pads });
        world.insert_resource(RaceSettings(settings));
        world.insert_resource(RaceClock {
            phase: RacePhase::Countdown,
            countdown: COUNTDOWN,
            elapsed: 0.0,
            tick: 0,
            finish_deadline: None,
            message: "GET READY".into(),
            rng,
        });
        world.insert_resource(RaceEvents::default());
        world.insert_resource(LocalInput::default());

        let mut schedule = Schedule::default();
        schedule.add_systems(
            (
                apply_local_input_system,
                ai_driver_system,
                clock_and_countdown_system,
                move_racers_system,
                collide_ships_system,
                fire_weapons_system,
                step_projectiles_system,
                collect_pickups_system,
                check_finish_system,
            )
                .chain(),
        );

        let racers_q = world.query();
        let pickups_q = world.query();
        let projectiles_q = world.query();

        Self {
            world,
            schedule,
            racers_q,
            pickups_q,
            projectiles_q,
        }
    }

    pub fn track(&self) -> &Track {
        &self.world.resource::<TrackRes>().track
    }

    pub fn boost_pads(&self) -> &[Vec2] {
        &self.world.resource::<TrackRes>().boost_pads
    }

    pub fn step(&mut self, local_input: Input) {
        self.world.resource_mut::<LocalInput>().0 = local_input;
        self.schedule.run(&mut self.world);
    }

    pub fn snapshot(&mut self) -> RaceSnapshot {
        let track = &self.world.resource::<TrackRes>().track;
        let settings = self.world.resource::<RaceSettings>().0;
        let clock = self.world.resource::<RaceClock>();
        let phase = clock.phase;
        let countdown = clock.countdown;
        let elapsed = clock.elapsed;
        let tick = clock.tick;
        let message = clock.message.clone();
        let events = self.world.resource::<RaceEvents>().0.clone();

        let racers: Vec<RacerView> = self
            .racers_q
            .iter(&self.world)
            .map(|(pilot, pose, vel, hull, prog, loadout)| RacerView {
                id: pilot.id,
                ship: pilot.ship,
                is_local: pilot.is_local,
                position: pose.position,
                velocity: vel.linear,
                angle: pose.angle,
                turn_rate: vel.turn_rate,
                boost: vel.boost,
                hull: hull.hp,
                lap: prog.lap,
                next_checkpoint: prog.next_checkpoint,
                weapon: loadout.weapon,
                respawn: hull.respawn,
                protection: hull.protection,
                finish_time: prog.finish_time,
                dnf: prog.dnf,
                progress_score: racer_progress(track, pose.position, prog),
            })
            .collect();

        let class = |r: &RacerView| {
            if r.finish_time.is_some() {
                0
            } else if !r.dnf {
                1
            } else {
                2
            }
        };
        let mut standings: Vec<usize> = (0..racers.len()).collect();
        standings.sort_by(|&a, &b| {
            let (ra, rb) = (&racers[a], &racers[b]);
            class(ra).cmp(&class(rb)).then_with(|| match (ra.finish_time, rb.finish_time) {
                (Some(x), Some(y)) => x.total_cmp(&y),
                _ => rb.progress_score.total_cmp(&ra.progress_score),
            })
        });

        let pickups = self.pickups_q.iter(&self.world).copied().collect();
        let projectiles = self.projectiles_q.iter(&self.world).copied().collect();

        RaceSnapshot {
            settings,
            phase,
            countdown,
            elapsed,
            tick,
            message,
            racers,
            standings,
            pickups,
            projectiles,
            events,
        }
    }

    /// Serializes the full deterministic race state into a compact binary snapshot (~1 KB).
    /// Track geometry regenerates deterministically from `track.seed`.
    pub fn save_state(&self) -> Vec<u8> {
        const MAGIC: [u8; 4] = *b"SSW1";
        let track = &self.world.resource::<TrackRes>().track;
        let settings = self.world.resource::<RaceSettings>().0;
        let clock = self.world.resource::<RaceClock>();

        let mut racers: Vec<(Pilot, Pose, Velocity, Hull, Progress, Loadout)> = self
            .world
            .iter_entities()
            .filter_map(|e| {
                Some((
                    *e.get::<Pilot>()?,
                    *e.get::<Pose>()?,
                    *e.get::<Velocity>()?,
                    *e.get::<Hull>()?,
                    *e.get::<Progress>()?,
                    *e.get::<Loadout>()?,
                ))
            })
            .collect();
        racers.sort_by_key(|r| r.0.id);

        let mut pickups: Vec<PickupNode> = self
            .world
            .iter_entities()
            .filter_map(|e| e.get::<PickupNode>().copied())
            .collect();
        pickups.sort_by(|a, b| {
            a.position
                .x
                .to_bits()
                .cmp(&b.position.x.to_bits())
                .then_with(|| a.position.y.to_bits().cmp(&b.position.y.to_bits()))
        });

        let projectiles: Vec<ProjectileNode> = self
            .world
            .iter_entities()
            .filter_map(|e| e.get::<ProjectileNode>().copied())
            .collect();

        let mut out = Vec::with_capacity(1024);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&track.seed.to_le_bytes());
        out.extend_from_slice(&settings.speed.to_le_bytes());
        out.push(settings.laps);

        let phase_byte = match clock.phase {
            RacePhase::Countdown => 0u8,
            RacePhase::Racing => 1,
            RacePhase::Finished => 2,
        };
        out.push(phase_byte);
        out.extend_from_slice(&clock.countdown.to_le_bytes());
        out.extend_from_slice(&clock.elapsed.to_le_bytes());
        out.extend_from_slice(&clock.tick.to_le_bytes());
        match clock.finish_deadline {
            Some(d) => {
                out.push(1);
                out.extend_from_slice(&d.to_le_bytes());
            }
            None => out.push(0),
        }
        out.extend_from_slice(&clock.rng.to_le_bytes());
        let msg = clock.message.as_bytes();
        let msg_len = msg.len().min(64);
        out.push(msg_len as u8);
        out.extend_from_slice(&msg[..msg_len]);

        out.push(racers.len() as u8);
        for (p, pose, vel, hull, prog, loadout) in racers {
            out.push(p.id);
            out.push(p.ship as u8);
            out.push(u8::from(p.is_local));
            out.extend_from_slice(&p.ai_lane.to_le_bytes());
            out.extend_from_slice(&p.ai_skill.to_le_bytes());
            out.push(u8::from(p.ai_prefers_branch));

            out.extend_from_slice(&pose.position.x.to_le_bytes());
            out.extend_from_slice(&pose.position.y.to_le_bytes());
            out.extend_from_slice(&pose.angle.to_le_bytes());

            out.extend_from_slice(&vel.linear.x.to_le_bytes());
            out.extend_from_slice(&vel.linear.y.to_le_bytes());
            out.extend_from_slice(&vel.turn_rate.to_le_bytes());
            out.extend_from_slice(&vel.boost.to_le_bytes());
            out.extend_from_slice(&vel.slow.to_le_bytes());

            out.extend_from_slice(&hull.hp.to_le_bytes());
            out.extend_from_slice(&hull.respawn.to_le_bytes());
            out.extend_from_slice(&hull.protection.to_le_bytes());

            out.push(prog.lap);
            out.extend_from_slice(&(prog.next_checkpoint as u16).to_le_bytes());
            out.extend_from_slice(&(prog.last_safe as u16).to_le_bytes());
            match prog.finish_time {
                Some(t) => {
                    out.push(1);
                    out.extend_from_slice(&t.to_le_bytes());
                }
                None => out.push(0),
            }
            out.push(u8::from(prog.dnf));

            let w_byte = match loadout.weapon {
                None => 0u8,
                Some(Weapon::Seeker) => 1,
                Some(Weapon::Mine) => 2,
                Some(Weapon::Pulse) => 3,
            };
            out.push(w_byte);
            out.push(u8::from(loadout.fire_held));
        }

        out.push(pickups.len() as u8);
        for pk in pickups {
            out.extend_from_slice(&pk.position.x.to_le_bytes());
            out.extend_from_slice(&pk.position.y.to_le_bytes());
            out.extend_from_slice(&pk.cooldown.to_le_bytes());
        }

        out.push(projectiles.len() as u8);
        for pr in projectiles {
            out.extend_from_slice(&pr.position.x.to_le_bytes());
            out.extend_from_slice(&pr.position.y.to_le_bytes());
            out.extend_from_slice(&pr.angle.to_le_bytes());
            let w_byte = match pr.weapon {
                Weapon::Seeker => 1u8,
                Weapon::Mine => 2,
                Weapon::Pulse => 3,
            };
            out.push(w_byte);
            out.push(pr.owner);
            out.push(pr.target.unwrap_or(0));
            out.extend_from_slice(&pr.life.to_le_bytes());
            out.extend_from_slice(&pr.arm.to_le_bytes());
        }
        out
    }

    /// Reconstructs an exact [`RaceWorld`] from bytes written by [`RaceWorld::save_state`].
    pub fn load_state(data: &[u8]) -> Option<RaceWorld> {
        const MAGIC: [u8; 4] = *b"SSW1";
        let mut cur = 0usize;
        let take = |cur: &mut usize, n: usize| -> Option<&[u8]> {
            let slice = data.get(*cur..*cur + n)?;
            *cur += n;
            Some(slice)
        };
        let ru8 = |c: &mut usize| take(c, 1).map(|b| b[0]);
        let ru16 = |c: &mut usize| take(c, 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
        let ru64 = |c: &mut usize| take(c, 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()));
        let rf32 = |c: &mut usize| {
            let v = f32::from_le_bytes(take(c, 4)?.try_into().ok()?);
            v.is_finite().then_some(v)
        };

        if take(&mut cur, 4)? != MAGIC {
            return None;
        }
        let seed = ru64(&mut cur)?;
        let settings = Settings {
            speed: ru16(&mut cur)?,
            laps: ru8(&mut cur)?,
        };
        if !settings.valid() {
            return None;
        }
        let phase = match ru8(&mut cur)? {
            0 => RacePhase::Countdown,
            1 => RacePhase::Racing,
            2 => RacePhase::Finished,
            _ => return None,
        };
        let countdown = rf32(&mut cur)?;
        let elapsed = rf32(&mut cur)?;
        let tick = ru64(&mut cur)?;
        let finish_deadline = match ru8(&mut cur)? {
            0 => None,
            1 => Some(rf32(&mut cur)?),
            _ => return None,
        };
        let rng = ru64(&mut cur)?;
        let msg_len = ru8(&mut cur)? as usize;
        let message = std::str::from_utf8(take(&mut cur, msg_len)?).ok()?.to_string();

        let track = Track::generate(seed);
        let boost_pads = track.boost_pads();
        let gates = track.gate_count();

        let racer_count = ru8(&mut cur)? as usize;
        if racer_count == 0 || racer_count > MAX_RACERS {
            return None;
        }
        let mut racers = Vec::with_capacity(racer_count);
        for _ in 0..racer_count {
            let id = ru8(&mut cur)?;
            let ship = ru8(&mut cur)? as usize;
            if ship >= SHIPS.len() {
                return None;
            }
            let is_local = ru8(&mut cur)? != 0;
            let ai_lane = rf32(&mut cur)?;
            let ai_skill = rf32(&mut cur)?;
            let ai_prefers_branch = ru8(&mut cur)? != 0;

            let pose = Pose {
                position: Vec2::new(rf32(&mut cur)?, rf32(&mut cur)?),
                angle: rf32(&mut cur)?,
            };
            let vel = Velocity {
                linear: Vec2::new(rf32(&mut cur)?, rf32(&mut cur)?),
                turn_rate: rf32(&mut cur)?,
                boost: rf32(&mut cur)?,
                slow: rf32(&mut cur)?,
            };
            let hull = Hull {
                hp: rf32(&mut cur)?.clamp(0.0, 100.0),
                respawn: rf32(&mut cur)?,
                protection: rf32(&mut cur)?,
            };
            let lap = ru8(&mut cur)?;
            let next_checkpoint = ru16(&mut cur)? as usize;
            let last_safe = ru16(&mut cur)? as usize;
            if next_checkpoint >= gates || last_safe >= gates {
                return None;
            }
            let finish_time = match ru8(&mut cur)? {
                0 => None,
                1 => Some(rf32(&mut cur)?),
                _ => return None,
            };
            let dnf = ru8(&mut cur)? != 0;
            let weapon = match ru8(&mut cur)? {
                0 => None,
                1 => Some(Weapon::Seeker),
                2 => Some(Weapon::Mine),
                3 => Some(Weapon::Pulse),
                _ => return None,
            };
            let fire_held = ru8(&mut cur)? != 0;
            racers.push((
                Pilot { id, ship, is_local, ai_lane, ai_skill, ai_prefers_branch },
                pose,
                vel,
                hull,
                Progress { lap, next_checkpoint, last_safe, finish_time, dnf },
                Loadout { weapon, fire_held },
            ));
        }

        let pickup_count = ru8(&mut cur)? as usize;
        if pickup_count > 64 {
            return None;
        }
        let mut pickups = Vec::with_capacity(pickup_count);
        for _ in 0..pickup_count {
            pickups.push(PickupNode {
                position: Vec2::new(rf32(&mut cur)?, rf32(&mut cur)?),
                cooldown: rf32(&mut cur)?,
            });
        }

        let proj_count = ru8(&mut cur)? as usize;
        if proj_count > MAX_PROJECTILES {
            return None;
        }
        let mut projectiles = Vec::with_capacity(proj_count);
        for _ in 0..proj_count {
            let pos = Vec2::new(rf32(&mut cur)?, rf32(&mut cur)?);
            let angle = rf32(&mut cur)?;
            let weapon = match ru8(&mut cur)? {
                1 => Weapon::Seeker,
                2 => Weapon::Mine,
                3 => Weapon::Pulse,
                _ => return None,
            };
            let owner = ru8(&mut cur)?;
            let target_raw = ru8(&mut cur)?;
            let target = (target_raw != 0).then_some(target_raw);
            let life = rf32(&mut cur)?;
            let arm = rf32(&mut cur)?;
            projectiles.push(ProjectileNode { position: pos, angle, weapon, owner, target, life, arm });
        }

        if cur != data.len() {
            return None;
        }

        let mut world = World::new();
        for (p, pose, vel, hull, prog, loadout) in racers {
            world.spawn((p, pose, vel, hull, prog, loadout, PilotInput::default()));
        }
        for pk in pickups {
            world.spawn(pk);
        }
        for pr in projectiles {
            world.spawn(pr);
        }
        world.insert_resource(TrackRes { track, boost_pads });
        world.insert_resource(RaceSettings(settings));
        world.insert_resource(RaceClock {
            phase,
            countdown,
            elapsed,
            tick,
            finish_deadline,
            message,
            rng,
        });
        world.insert_resource(RaceEvents::default());
        world.insert_resource(LocalInput::default());

        let mut schedule = Schedule::default();
        schedule.add_systems(
            (
                apply_local_input_system,
                ai_driver_system,
                clock_and_countdown_system,
                move_racers_system,
                collide_ships_system,
                fire_weapons_system,
                step_projectiles_system,
                collect_pickups_system,
                check_finish_system,
            )
                .chain(),
        );
        let racers_q = world.query();
        let pickups_q = world.query();
        let projectiles_q = world.query();

        Some(RaceWorld {
            world,
            schedule,
            racers_q,
            pickups_q,
            projectiles_q,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go() -> Input {
        Input {
            throttle: 1.0,
            ..Input::default()
        }
    }

    fn skip_countdown(race: &mut RaceWorld) {
        for _ in 0..185 {
            race.step(Input::default());
        }
        assert_eq!(race.snapshot().phase, RacePhase::Racing);
    }

    #[test]
    fn tracks_are_valid_deterministic_and_varied() {
        for seed in 0..30u64 {
            let t = Track::generate(seed);
            assert!(t.valid(), "seed {seed}");
            assert_eq!(t, Track::generate(seed));
            assert!(!t.branches.is_empty(), "seed {seed} has no fork");
        }
        assert_ne!(Track::generate(1).points, Track::generate(2).points);
    }

    #[test]
    fn countdown_holds_ships_then_launches_and_accelerates() {
        let mut race = RaceWorld::new(3, Settings::default(), 0, 7);
        let initial = race.snapshot();
        assert_eq!(initial.racers.len(), 8);
        assert_eq!(initial.phase, RacePhase::Countdown);

        for _ in 0..60 {
            race.step(go());
        }
        let during = race.snapshot();
        assert_eq!(during.phase, RacePhase::Countdown);
        assert_eq!(during.racers[0].position, initial.racers[0].position);

        for _ in 0..130 {
            race.step(go());
        }
        assert_eq!(race.snapshot().phase, RacePhase::Racing);

        for _ in 0..120 {
            race.step(go());
        }
        let moved = race.snapshot();
        let local = moved.racers.iter().find(|r| r.is_local).unwrap();
        assert!(local.velocity.len() > 800.0, "ship accelerated: {}", local.velocity.len());
        for r in &moved.racers {
            assert!(r.velocity.len() > 400.0, "racer {} speed {}", r.id, r.velocity.len());
            assert!(race.track().nearest(r.position).1 <= race.track().width * 0.5 + 1.0);
        }
    }

    #[test]
    fn steering_and_banking_respond_smoothly_and_recover() {
        let mut race = RaceWorld::new(7, Settings::default(), 1, 0);
        skip_countdown(&mut race);
        for _ in 0..60 {
            race.step(go());
        }
        let before = race.snapshot().racers[0].angle;
        for _ in 0..30 {
            race.step(Input {
                throttle: 1.0,
                steer: 1.0,
                ..Input::default()
            });
        }
        let turned = race.snapshot().racers[0];
        assert!(wrap_angle(turned.angle - before) > 0.1);
        assert!(turned.bank_angle() > 0.05);
    }

    #[test]
    fn analog_steering_and_throttle_scale_proportionally() {
        let run = |steer: f32, throttle: f32| {
            let mut race = RaceWorld::new(7, Settings::default(), 0, 0);
            skip_countdown(&mut race);
            for _ in 0..45 {
                race.step(Input { throttle, steer, ..Input::default() });
            }
            let r = race.snapshot().racers[0];
            (r.angle, r.velocity.len())
        };
        let (a_zero, v_full) = run(0.0, 1.0);
        let (_, v_half) = run(0.0, 0.5);
        assert!(v_half > 200.0 && v_half < v_full * 0.75, "half throttle={v_half}, full={v_full}");

        let (a_half, _) = run(0.4, 1.0);
        let (a_full, _) = run(1.0, 1.0);
        let d_half = wrap_angle(a_half - a_zero);
        let d_full = wrap_angle(a_full - a_zero);
        assert!(d_half > 0.05 && d_half < d_full * 0.75, "half steer={d_half}, full={d_full}");
    }

    #[test]
    fn save_and_load_state_reproduces_exact_race_simulation() {
        let mut race = RaceWorld::new(4, Settings::default(), 2, 7);
        skip_countdown(&mut race);
        for i in 0..90 {
            let steer = if i % 40 < 20 { 0.35 } else { -0.25 };
            race.step(Input { throttle: 1.0, steer, fire: i == 50, ..Input::default() });
        }
        let snapshot = race.save_state();
        assert!(snapshot.len() < 4096, "compact snapshot: {} bytes", snapshot.len());

        // Corrupt header must fail safely.
        let mut bad = snapshot.clone();
        bad[0] = b'X';
        assert!(RaceWorld::load_state(&bad).is_none());

        // Restore into a brand-new RaceWorld and step both with identical input!
        let mut restored = RaceWorld::load_state(&snapshot).expect("valid snapshot");
        for i in 0..90 {
            let input = Input {
                throttle: 0.9,
                steer: ((i as f32) * 0.08).sin() * 0.6,
                fire: i == 25,
                ..Input::default()
            };
            race.step(input);
            restored.step(input);
        }
        let s1 = race.snapshot();
        let s2 = restored.snapshot();
        assert_eq!(s1.tick, s2.tick);
        assert_eq!(s1.racers.len(), s2.racers.len());
        for (a, b) in s1.racers.iter().zip(s2.racers.iter()) {
            assert_eq!(a.position, b.position);
            assert_eq!(a.velocity, b.velocity);
            assert_eq!(a.angle, b.angle);
            assert_eq!(a.turn_rate, b.turn_rate);
            assert_eq!(a.hull, b.hull);
        }
        assert_eq!(race.save_state(), restored.save_state());
    }

    #[test]
    fn boost_pad_grants_120_percent_speed() {
        let mut race = RaceWorld::new(2, Settings::default(), 0, 0);
        skip_countdown(&mut race);
        let pad = race.boost_pads()[0];
        let dir = race.track().tangent(pad);
        let mut q = race.world.query::<(&mut Pose, &mut Velocity)>();
        for (mut pose, mut vel) in q.iter_mut(&mut race.world) {
            pose.position = pad - dir * (PAD_RADIUS + 5.0);
            pose.angle = dir.y.atan2(dir.x);
            vel.linear = dir * 1000.0;
        }
        race.step(go());
        let snap = race.snapshot();
        assert!(snap.racers[0].boost > 3.0);
        assert!((snap.racers[0].velocity.len() - 2400.0).abs() < 5.0);
        assert!(snap.events.iter().any(|e| e.kind == EventKind::Boost));
    }

    #[test]
    fn ai_pack_completes_sustained_laps_cleanly() {
        let mut race = RaceWorld::new(5, Settings { speed: 1000, laps: 1 }, 0, 3);
        skip_countdown(&mut race);
        for _ in 0..60 * 10 {
            race.step(go());
        }
        let snap = race.snapshot();
        let ai_advanced = snap
            .racers
            .iter()
            .filter(|r| !r.is_local)
            .all(|r| r.next_checkpoint > 2 || r.lap > 0);
        assert!(ai_advanced, "AI racers should progress around the circuit");
    }
}
