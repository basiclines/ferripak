use starfall_bastion::gameplay::{GameSnapshot, GameState, InputFrame, advance};

#[test]
fn domain_boundary_advances_a_deterministic_tick() {
    let mut game = GameSnapshot {
        state: GameState::Playing,
        ..GameSnapshot::default()
    };

    let events = advance(&mut game, InputFrame::default());

    assert_eq!(game.tick, 1);
    assert_eq!(events[0].tick, game.tick);
}
