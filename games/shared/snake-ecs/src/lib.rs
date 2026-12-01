//! Snake 3D rules as Bevy ECS data and systems, shared by the Ferripak Core Snake cartridges:
//! a 12 x 12 board with wrap-around edges and a seeded pill sequence.
//!
//! Each body cube is a `Segment` entity, the board is the `Snake` resource, and the host sends
//! `Press` messages in and receives `Sound` messages out. It writes `Delta` before each frame.
use bevy_ecs::prelude::*;

pub const GRID: i32 = 12;
pub const STEP: f32 = 0.16;
/// Frame header: palette, score, best, moving, pill x, y, z, spin, segment count.
pub const HEADER: usize = 9;
/// Per segment, head first: x, y, z, tilt, turn, size.
pub const STRIDE: usize = 6;
const HALF: f32 = GRID as f32 / 2.0 - 0.5;

pub struct Palette {
    pub sky: u32,
    pub floor: u32,
    pub snake: u32,
    pub head: u32,
    pub pill: u32,
}

pub const PALETTES: [Palette; 6] = [
    Palette { sky: 0x101724, floor: 0x1d2a3a, snake: 0x22d3b6, head: 0x8bffe9, pill: 0xff5d73 },
    Palette { sky: 0x2a1036, floor: 0x4a1d4f, snake: 0xff9f43, head: 0xffd29a, pill: 0x3ee0ff },
    Palette { sky: 0x0f2614, floor: 0x1f3d22, snake: 0xb6f23a, head: 0xeaffb0, pill: 0xff4fd8 },
    Palette { sky: 0x071b3a, floor: 0x0f2f5c, snake: 0x4fa3ff, head: 0xc2e0ff, pill: 0xffd23f },
    Palette { sky: 0x3a0d22, floor: 0x5c1638, snake: 0xff5fa2, head: 0xffc2dc, pill: 0x7cff6b },
    Palette { sky: 0x1e1a10, floor: 0x3a3220, snake: 0xffc93c, head: 0xfff1c2, pill: 0x9b6bff },
];

type Cell = (i32, i32);

#[derive(Message, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    Restart,
}

#[derive(Message, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    Eat,
    Crash,
}

/// Seconds since the previous frame.
#[derive(Resource, Default)]
pub struct Delta(pub f32);

#[derive(Resource)]
pub struct Snake {
    pub dir: Cell,
    pub queue: Vec<Cell>,
    pub moving: bool,
    pub clock: f32,
    pub phase: f32,
    pub time: f32,
    pub score: u32,
    pub best: u32,
    pub palette: usize,
    pub seed: u32,
    pub pill: Cell,
}

impl Default for Snake {
    fn default() -> Self {
        Self {
            dir: (1, 0),
            queue: Vec::new(),
            moving: false,
            clock: 0.0,
            phase: 0.0,
            time: 0.0,
            score: 0,
            best: 0,
            palette: 0,
            seed: 7,
            pill: (9, 6),
        }
    }
}

/// One body cube. Index 0 is the head. It glides from `px`/`pz` to `x`/`z` during a step.
#[derive(Component, Clone, Copy, Debug)]
pub struct Segment {
    pub index: usize,
    pub x: i32,
    pub z: i32,
    pub px: i32,
    pub pz: i32,
}

impl Snake {
    pub fn header(&self, count: usize) -> [f32; HEADER] {
        [
            self.palette as f32,
            self.score as f32,
            self.best as f32,
            f32::from(u8::from(self.moving)),
            self.pill.0 as f32 - HALF,
            0.45 + 0.12 * (self.time * 4.0).sin(),
            self.pill.1 as f32 - HALF,
            self.time * 2.0,
            count as f32,
        ]
    }

    /// Segments glide between cells and wobble while the snake moves. Wrapping across an edge snaps.
    pub fn pose(&self, segment: &Segment) -> [f32; STRIDE] {
        let t = if self.moving { self.clock / STEP } else { 1.0 };
        let glide = |from: i32, to: i32| if (to - from).abs() > 1 { to as f32 } else { from as f32 + (to - from) as f32 * t };
        let size = if segment.index == 0 { 0.92 } else { 0.8 };
        let wobble = 0.28 * (self.phase * 9.0 - segment.index as f32 * 0.8).sin();
        [glide(segment.px, segment.x) - HALF, size / 2.0, glide(segment.pz, segment.z) - HALF, wobble * 0.6, wobble, size]
    }

    fn place_pill(&mut self, taken: &[Cell]) {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let cells = (GRID * GRID) as u64;
        for i in 0..cells {
            let cell = ((u64::from(self.seed) + i) % cells) as i32;
            let pill = (cell % GRID, cell / GRID);
            if !taken.contains(&pill) {
                self.pill = pill;
                return;
            }
        }
    }
}

pub fn spawn_snake(mut commands: Commands) {
    spawn_start(&mut commands);
}

fn spawn_start(commands: &mut Commands) {
    for (index, x) in [6, 5, 4].into_iter().enumerate() {
        commands.spawn(Segment { index, x, z: 6, px: x, pz: 6 });
    }
}

fn restart(commands: &mut Commands, snake: &mut Snake, segments: impl Iterator<Item = Entity>) {
    segments.for_each(|entity| commands.entity(entity).despawn());
    *snake = Snake { best: snake.best, time: snake.time, ..Snake::default() };
    spawn_start(commands);
}

/// Any D-pad press starts the snake. Up to two turns queue, so quick corners survive a single step;
/// repeating the current direction or reversing into the body is ignored.
pub fn steer(
    mut presses: MessageReader<Press>,
    mut snake: ResMut<Snake>,
    segments: Query<Entity, With<Segment>>,
    mut commands: Commands,
) {
    for press in presses.read() {
        let dir = match press {
            Press::Up => (0, -1),
            Press::Down => (0, 1),
            Press::Left => (-1, 0),
            Press::Right => (1, 0),
            Press::Restart => {
                restart(&mut commands, &mut snake, segments.iter());
                continue;
            }
        };
        snake.moving = true;
        let last = snake.queue.last().copied().unwrap_or(snake.dir);
        if snake.queue.len() < 2 && dir != last && dir != (-last.0, -last.1) {
            snake.queue.push(dir);
        }
    }
}

/// Delta is capped below STEP, so a slow frame takes at most one step and the snake never skips a cell.
pub fn advance(
    delta: Res<Delta>,
    mut snake: ResMut<Snake>,
    mut segments: Query<(Entity, &mut Segment)>,
    mut commands: Commands,
    mut sounds: MessageWriter<Sound>,
) {
    let dt = delta.0.min(0.1);
    snake.time += dt;
    if !snake.moving {
        return;
    }
    snake.phase += dt;
    snake.clock += dt;
    if snake.clock < STEP {
        return;
    }
    snake.clock -= STEP;
    if !snake.queue.is_empty() {
        snake.dir = snake.queue.remove(0);
    }

    let mut body: Vec<_> = segments.iter_mut().collect();
    body.sort_by_key(|(_, segment)| segment.index);
    let head = ((body[0].1.x + snake.dir.0).rem_euclid(GRID), (body[0].1.z + snake.dir.1).rem_euclid(GRID));
    let ate = head == snake.pill;
    let solid = if ate { body.len() } else { body.len() - 1 };
    if body[..solid].iter().any(|(_, segment)| (segment.x, segment.z) == head) {
        snake.best = snake.best.max(snake.score);
        restart(&mut commands, &mut snake, body.iter().map(|(entity, _)| *entity));
        sounds.write(Sound::Crash);
        return;
    }

    let mut to = head;
    for (_, segment) in &mut body {
        let from = (segment.x, segment.z);
        **segment = Segment { px: from.0, pz: from.1, x: to.0, z: to.1, ..**segment };
        to = from;
    }
    if !ate {
        return;
    }
    // `to` is now the cell the tail just left, where the new cube appears.
    commands.spawn(Segment { index: body.len(), x: to.0, z: to.1, px: to.0, pz: to.1 });
    snake.score += 1;
    snake.best = snake.best.max(snake.score);
    snake.palette = (snake.palette + 1) % PALETTES.len();
    let mut taken: Vec<Cell> = body.iter().map(|(_, segment)| (segment.x, segment.z)).collect();
    taken.push(to);
    snake.place_pill(&taken);
    sounds.write(Sound::Eat);
}

const STATE_MAGIC: [u8; 4] = *b"SNK1";

/// Deterministic snapshot of a Snake ECS world for RetroArch Save States and Rewind.
pub fn save_world(world: &World) -> Vec<u8> {
    let snake = world.resource::<Snake>();
    let mut segments: Vec<Segment> = world
        .iter_entities()
        .filter_map(|e| e.get::<Segment>().copied())
        .collect();
    segments.sort_by_key(|s| s.index);

    let mut out = Vec::with_capacity(64 + segments.len() * 18);
    out.extend_from_slice(&STATE_MAGIC);
    out.extend_from_slice(&snake.dir.0.to_le_bytes());
    out.extend_from_slice(&snake.dir.1.to_le_bytes());
    out.push(snake.queue.len().min(2) as u8);
    for &(qx, qz) in snake.queue.iter().take(2) {
        out.extend_from_slice(&qx.to_le_bytes());
        out.extend_from_slice(&qz.to_le_bytes());
    }
    out.push(u8::from(snake.moving));
    out.push(snake.palette as u8);
    out.extend_from_slice(&snake.clock.to_le_bytes());
    out.extend_from_slice(&snake.phase.to_le_bytes());
    out.extend_from_slice(&snake.time.to_le_bytes());
    out.extend_from_slice(&snake.score.to_le_bytes());
    out.extend_from_slice(&snake.best.to_le_bytes());
    out.extend_from_slice(&snake.seed.to_le_bytes());
    out.extend_from_slice(&snake.pill.0.to_le_bytes());
    out.extend_from_slice(&snake.pill.1.to_le_bytes());
    out.extend_from_slice(&(segments.len() as u16).to_le_bytes());
    for s in segments {
        out.extend_from_slice(&(s.index as u16).to_le_bytes());
        out.extend_from_slice(&s.x.to_le_bytes());
        out.extend_from_slice(&s.z.to_le_bytes());
        out.extend_from_slice(&s.px.to_le_bytes());
        out.extend_from_slice(&s.pz.to_le_bytes());
    }
    out
}

/// Restores a Snake ECS world from bytes produced by [`save_world`]. Returns `false` if invalid.
pub fn load_world(world: &mut World, data: &[u8]) -> bool {
    let mut cur = 0usize;
    let take = |cur: &mut usize, n: usize| -> Option<&[u8]> {
        let slice = data.get(*cur..*cur + n)?;
        *cur += n;
        Some(slice)
    };
    let read_u8 = |cur: &mut usize| take(cur, 1).map(|b| b[0]);
    let read_u16 = |cur: &mut usize| take(cur, 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let read_u32 = |cur: &mut usize| take(cur, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let read_i32 = |cur: &mut usize| take(cur, 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let read_f32 = |cur: &mut usize| take(cur, 4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]));

    if take(&mut cur, 4) != Some(&STATE_MAGIC) {
        return false;
    }
    let (Some(dx), Some(dz), Some(qlen)) = (read_i32(&mut cur), read_i32(&mut cur), read_u8(&mut cur)) else {
        return false;
    };
    if qlen > 2 {
        return false;
    }
    let mut queue = Vec::with_capacity(qlen as usize);
    for _ in 0..qlen {
        let (Some(qx), Some(qz)) = (read_i32(&mut cur), read_i32(&mut cur)) else {
            return false;
        };
        queue.push((qx, qz));
    }
    let (Some(moving), Some(palette)) = (read_u8(&mut cur), read_u8(&mut cur)) else {
        return false;
    };
    if (palette as usize) >= PALETTES.len() {
        return false;
    }
    let (Some(clock), Some(phase), Some(time)) = (read_f32(&mut cur), read_f32(&mut cur), read_f32(&mut cur)) else {
        return false;
    };
    if !clock.is_finite() || !phase.is_finite() || !time.is_finite() {
        return false;
    }
    let (Some(score), Some(best), Some(seed)) = (read_u32(&mut cur), read_u32(&mut cur), read_u32(&mut cur)) else {
        return false;
    };
    let (Some(px), Some(pz), Some(count)) = (read_i32(&mut cur), read_i32(&mut cur), read_u16(&mut cur)) else {
        return false;
    };
    if count == 0 || (count as i32) > GRID * GRID {
        return false;
    }
    let mut segments = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let (Some(index), Some(x), Some(z), Some(spx), Some(spz)) = (
            read_u16(&mut cur),
            read_i32(&mut cur),
            read_i32(&mut cur),
            read_i32(&mut cur),
            read_i32(&mut cur),
        ) else {
            return false;
        };
        segments.push(Segment { index: index as usize, x, z, px: spx, pz: spz });
    }
    if cur != data.len() {
        return false;
    }

    let existing: Vec<Entity> = world
        .iter_entities()
        .filter(|e| e.contains::<Segment>())
        .map(|e| e.id())
        .collect();
    for entity in existing {
        world.despawn(entity);
    }
    for segment in segments {
        world.spawn(segment);
    }
    *world.resource_mut::<Snake>() = Snake {
        dir: (dx, dz),
        queue,
        moving: moving != 0,
        clock,
        phase,
        time,
        score,
        best,
        palette: palette as usize,
        seed,
        pill: (px, pz),
    };
    true
}

/// Resets the Snake ECS board back to its initial 3-segment idle pose while preserving `best`.
pub fn reset_world(world: &mut World) {
    let best = world.resource::<Snake>().best;
    let existing: Vec<Entity> = world
        .iter_entities()
        .filter(|e| e.contains::<Segment>())
        .map(|e| e.id())
        .collect();
    for entity in existing {
        world.despawn(entity);
    }
    *world.resource_mut::<Snake>() = Snake { best, ..Snake::default() };
    for (index, x) in [6, 5, 4].into_iter().enumerate() {
        world.spawn(Segment { index, x, z: 6, px: x, pz: 6 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::message::Messages;

    fn make_world() -> (World, Schedule) {
        let mut world = World::new();
        world.init_resource::<Snake>();
        world.insert_resource(Delta(1.0 / 60.0));
        world.init_resource::<Messages<Press>>();
        world.init_resource::<Messages<Sound>>();
        let mut startup = Schedule::default();
        startup.add_systems(spawn_snake);
        startup.run(&mut world);
        let mut schedule = Schedule::default();
        schedule.add_systems((steer, advance).chain());
        (world, schedule)
    }

    #[test]
    fn save_and_load_world_preserves_exact_future_simulation() {
        let (mut world, mut schedule) = make_world();
        world.write_message(Press::Right);
        for _ in 0..45 {
            schedule.run(&mut world);
            world.resource_mut::<Messages<Press>>().update();
        }
        // Should have eaten the starting pill at (9, 6) and be mid-step (non-zero clock).
        assert!(world.resource::<Snake>().score >= 1);
        let snap_clock = world.resource::<Snake>().clock;
        assert!(snap_clock > 0.05, "should be mid-step: {snap_clock}");

        let snap = save_world(&world);
        // Corrupt header must be rejected without mutating the world.
        let mut bad = snap.clone();
        bad[0] = b'Z';
        assert!(!load_world(&mut world, &bad));

        // Advance original 5 more frames (0.083s): crosses a step boundary ONLY if clock was preserved.
        world.write_message(Press::Up);
        for _ in 0..5 {
            schedule.run(&mut world);
            world.resource_mut::<Messages<Press>>().update();
        }
        let expected_clock = world.resource::<Snake>().clock;
        let expected_score = world.resource::<Snake>().score;
        let expected_pill = world.resource::<Snake>().pill;
        let mut expected_segs: Vec<(usize, i32, i32)> = world
            .iter_entities()
            .filter_map(|e| e.get::<Segment>().map(|s| (s.index, s.x, s.z)))
            .collect();
        expected_segs.sort();

        // Reset, restore snapshot, replay identical input -> live ECS state must match exactly!
        reset_world(&mut world);
        assert_eq!(world.resource::<Snake>().score, 0);
        assert!(load_world(&mut world, &snap));
        assert!((world.resource::<Snake>().clock - snap_clock).abs() < 1e-6);
        world.write_message(Press::Up);
        for _ in 0..5 {
            schedule.run(&mut world);
            world.resource_mut::<Messages<Press>>().update();
        }
        assert!((world.resource::<Snake>().clock - expected_clock).abs() < 1e-6);
        assert_eq!(world.resource::<Snake>().score, expected_score);
        assert_eq!(world.resource::<Snake>().pill, expected_pill);
        let mut actual_segs: Vec<(usize, i32, i32)> = world
            .iter_entities()
            .filter_map(|e| e.get::<Segment>().map(|s| (s.index, s.x, s.z)))
            .collect();
        actual_segs.sort();
        assert_eq!(actual_segs, expected_segs);
    }
}
