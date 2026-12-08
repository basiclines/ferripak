use glimmer_circuit::gameplay::{
    Gameplay, bot::ATTRACT_TICKS, rules::GameEventKind, state::GameMode,
};

#[test]
fn seeded_attract_runs_repeat_and_show_the_full_gameplay_loop() {
    let first = run_attract();
    let second = run_attract();

    assert_eq!(first, second);
    let (trace, events, final_save, high_score) = first;
    assert_eq!(trace.len(), ATTRACT_TICKS as usize);
    assert!(events.contains(&GameEventKind::DewCollected));
    assert!(events.contains(&GameEventKind::RibbonPlaced));
    assert!(events.contains(&GameEventKind::GateCharged));
    assert!(events.contains(&GameEventKind::GateOpened));
    assert!(events.contains(&GameEventKind::NearMiss));
    assert_eq!(final_save.len(), 144);
    assert_eq!(high_score, 0);
}

fn run_attract() -> (Vec<(u32, i32, u8)>, Vec<GameEventKind>, Vec<u8>, u32) {
    let mut game = Gameplay::new();
    game.start_attract();
    let mut trace = Vec::new();
    let mut events = Vec::new();
    for _ in 0..ATTRACT_TICKS {
        let frame = game.tick(Default::default());
        trace.push((
            frame.snapshot.timing.elapsed_ticks,
            frame.snapshot.player.position.x,
            frame.snapshot.objectives.dew_lights,
        ));
        events.extend(frame.events.iter().map(|event| event.kind));
    }

    assert_eq!(game.state().run.mode, GameMode::Attract);
    (
        trace,
        events,
        game.save_state().to_vec(),
        game.state().run.best_score,
    )
}
