use tetrad_well::gameplay::*;

#[test]
fn gameplay_exposes_a_stable_snapshot() {
    let mut game = Gameplay::new();
    assert_eq!(game.snapshot(), GameSnapshot::default());

    let snapshot = game.tick();
    assert_eq!(snapshot.frame, 1);
    assert_eq!(snapshot.mode, GameMode::Title);
}
