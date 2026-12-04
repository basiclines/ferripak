// The gameplay peak is at most 26 events: 1 tick, 6 player-bolt hit/kill
// events, 13 enemy-bolt contact/damage events, 4 controls/beam events, and 2
// wave-transition events. Other transition paths do not exceed that bound.
pub const MAX_GAME_EVENTS_PER_TICK: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameEventKind {
    #[default]
    TickAdvanced,
    Started,
    WaveStarted,
    LeaderEntered,
    Paused,
    Resumed,
    ShotFired,
    EnemyHit,
    EnemyKilled,
    MatchingAbsorption,
    ShieldDamaged,
    ShieldBroken,
    PhaseChanged,
    BeamFired,
    BeamKilled,
    DiveTelegraph,
    WaveCleared,
    StageCleared,
    Damaged,
    GameOver,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameEvent {
    pub kind: GameEventKind,
    pub tick: u32,
    pub value: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameEvents {
    events: [GameEvent; MAX_GAME_EVENTS_PER_TICK],
    len: usize,
}

impl GameEvents {
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn capacity(&self) -> usize {
        MAX_GAME_EVENTS_PER_TICK
    }

    pub fn as_slice(&self) -> &[GameEvent] {
        &self.events[..self.len]
    }

    pub fn iter(&self) -> core::slice::Iter<'_, GameEvent> {
        self.as_slice().iter()
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub(crate) fn push(&mut self, event: GameEvent) {
        assert!(
            self.len < MAX_GAME_EVENTS_PER_TICK,
            "gameplay event capacity exceeded"
        );
        self.events[self.len] = event;
        self.len += 1;
    }
}

impl IntoIterator for GameEvents {
    type Item = GameEvent;
    type IntoIter = std::iter::Take<std::array::IntoIter<GameEvent, MAX_GAME_EVENTS_PER_TICK>>;

    fn into_iter(self) -> Self::IntoIter {
        let len = self.len;
        self.events.into_iter().take(len)
    }
}
