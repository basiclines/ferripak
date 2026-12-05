use hopper_crossing::gameplay::{
    AttractDriver, GameEventKind, GameMode, GameState, InputFrame, rules, save,
};

#[derive(Debug, PartialEq, Eq)]
struct DemoResult {
    state_digest: u32,
    input_digest: u32,
    hops: usize,
    near_misses: usize,
    sparks: usize,
    delivery_attempts: usize,
    road_rows: bool,
    river_rows: bool,
    carrier_transfers: usize,
    final_mode: GameMode,
    final_score: u32,
    final_lives: u8,
}

fn run_demo() -> DemoResult {
    let mut state = GameState::new_title();
    let driver = AttractDriver::new();
    let mut result = DemoResult {
        state_digest: 0x811c_9dc5,
        input_digest: 0x811c_9dc5,
        hops: 0,
        near_misses: 0,
        sparks: 0,
        delivery_attempts: 0,
        road_rows: false,
        river_rows: false,
        carrier_transfers: 0,
        final_mode: GameMode::Attract,
        final_score: 0,
        final_lives: 0,
    };
    let mut last_carrier = -1;
    for _ in 0..300 {
        let frame = InputFrame::default();
        result.input_digest = hash_update(result.input_digest, &[0]);
        rules::step(&mut state, frame);
        result.state_digest = hash_update(result.state_digest, &save::save_state(&state));
    }
    for _ in 0..1_800 {
        let intent = driver.intent(&state.snapshot());
        result.input_digest = hash_update(result.input_digest, &[direction_code(intent)]);
        let events = rules::step(&mut state, intent);
        result.state_digest = hash_update(result.state_digest, &save::save_state(&state));
        result.hops += events
            .iter()
            .filter(|event| event.kind == GameEventKind::Hop)
            .count();
        result.near_misses += events
            .iter()
            .filter(|event| event.kind == GameEventKind::NearMiss)
            .count();
        result.sparks += events
            .iter()
            .filter(|event| event.kind == GameEventKind::Spark)
            .count();
        result.delivery_attempts += events
            .iter()
            .filter(|event| event.kind == GameEventKind::DeliveryAttempt)
            .count();
        let row = state.courier.position.y;
        result.road_rows |= (1..=5).contains(&row);
        result.river_rows |= (7..=11).contains(&row);
        if state.world.carrier_lane >= 0 && state.world.carrier_lane != last_carrier {
            result.carrier_transfers += 1;
        }
        last_carrier = state.world.carrier_lane;
    }
    result.final_mode = state.mode;
    result.final_score = state.score;
    result.final_lives = state.courier.lives;
    result
}

fn direction_code(input: InputFrame) -> u8 {
    let hop = match input.hop {
        None => 0,
        Some(hopper_crossing::gameplay::Direction::North) => 1,
        Some(hopper_crossing::gameplay::Direction::South) => 2,
        Some(hopper_crossing::gameplay::Direction::East) => 3,
        Some(hopper_crossing::gameplay::Direction::West) => 4,
    };
    hop | (u8::from(input.brake) << 4) | (u8::from(input.rewind) << 5)
}

fn hash_update(mut hash: u32, bytes: &[u8]) -> u32 {
    for byte in bytes {
        hash = (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193);
    }
    hash
}

#[test]
fn fixed_seed_autoplay_is_repeatable_and_crosses_the_board() {
    let first = run_demo();
    let second = run_demo();

    assert_eq!(first, second);
    assert_ne!(first.state_digest, 0);
    assert_ne!(first.input_digest, 0);
    assert!(first.hops >= 40, "demo metrics: {first:?}");
    assert!(first.near_misses > 0, "demo metrics: {first:?}");
    assert!(first.sparks > 0, "demo metrics: {first:?}");
    assert!(first.road_rows);
    assert!(first.river_rows);
    assert!(first.carrier_transfers > 0);
    assert!(first.delivery_attempts > 0);
    assert_eq!(first.final_mode, GameMode::Title);
    assert_eq!(first.final_score, 0);
    assert_eq!(first.final_lives, 3);
}
