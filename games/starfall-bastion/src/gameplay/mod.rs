pub mod bot;
mod combat;
pub mod entities;
pub mod events;
mod input;
pub mod physics;
pub mod rules;
pub mod save;
pub mod stages;
pub mod state;

pub use rules::{GameEvent, GameEventKind, GameEvents, InputFrame, advance, advance_into};
pub use state::{
    CombatState, EntityState, FormationState, GameSnapshot, GameState, PlayerState, Polarity,
    ProgressionState,
};
