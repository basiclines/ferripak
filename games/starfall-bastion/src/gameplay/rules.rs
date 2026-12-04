use crate::gameplay::GameSnapshot;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputFrame {
    pub move_x: i8,
    pub fire: bool,
    pub phase: bool,
    pub beam: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameEventKind {
    #[default]
    TickAdvanced,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameEvent {
    pub kind: GameEventKind,
    pub tick: u32,
}

pub fn advance(snapshot: &mut GameSnapshot, _input: InputFrame) -> Vec<GameEvent> {
    snapshot.tick = snapshot.tick.wrapping_add(1);
    vec![GameEvent {
        kind: GameEventKind::TickAdvanced,
        tick: snapshot.tick,
    }]
}
