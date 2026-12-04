pub mod bot;
mod combat;
pub mod entities;
mod input;
pub mod physics;
pub mod rules;
pub mod save;
pub mod stages;
pub mod state;

pub use rules::{GameEvent, GameEventKind, InputFrame, advance};
pub use state::{
    CombatState, EntityState, FormationState, GameSnapshot, GameState, PlayerState, Polarity,
    ProgressionState,
};
