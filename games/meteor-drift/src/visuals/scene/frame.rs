use crate::gameplay::{GameMode, GameSnapshot};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneFrame {
    pub tick: u64,
    pub mode: GameMode,
    pub score: u32,
    pub wave: u16,
    pub lives: u8,
    pub combo: u16,
    pub burst_charge: u16,
    pub arena_radius: i32,
    pub meteor_count: usize,
    pub shot_count: usize,
    pub core_count: usize,
    pub skiff_position: (i32, i32),
}

pub fn build(snapshot: &GameSnapshot) -> SceneFrame {
    SceneFrame {
        tick: snapshot.tick,
        mode: snapshot.mode,
        score: snapshot.score,
        wave: snapshot.wave,
        lives: snapshot.lives,
        combo: snapshot.combo,
        burst_charge: snapshot.burst_charge,
        arena_radius: snapshot.arena_radius,
        meteor_count: snapshot.meteors.len(),
        shot_count: snapshot.shots.len(),
        core_count: snapshot.cores.len(),
        skiff_position: (snapshot.skiff.x, snapshot.skiff.y),
    }
}
