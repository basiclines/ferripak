use tetrad_well::gameplay::{AttractBot, GameEvent, Gameplay};

#[test]
fn seeded_bot_trace_is_repeatable_for_1800_ticks() {
    let mut left_game = Gameplay::new();
    let mut right_game = Gameplay::new();
    left_game.start_run(0x5EED);
    right_game.start_run(0x5EED);
    let mut left_bot = AttractBot::new(0xB07);
    let mut right_bot = AttractBot::new(0xB07);
    let mut trace_hash = 0xcbf2_9ce4_8422_2325u64;
    let mut event_flags = 0u16;
    let mut total_locks = 0;

    for _ in 0..1_800 {
        let left = left_bot.tick(&mut left_game);
        let right = right_bot.tick(&mut right_game);
        assert_eq!(left, right);
        event_flags |= left_game.events();
        total_locks += u32::from(left_game.events() & GameEvent::Locked.flag() != 0);
        for byte in left_game.save_state() {
            trace_hash ^= u64::from(byte);
            trace_hash = trace_hash.wrapping_mul(0x100_0000_01b3);
        }
    }

    assert_eq!(left_bot.ticks(), 1_800);
    assert!(left_game.lock_count() > 0);
    assert!(left_game.score() > 0);
    assert!(total_locks >= 20, "bot made only {total_locks} locks");
    assert_ne!(event_flags & GameEvent::GravityChanged.flag(), 0);
    assert_ne!(trace_hash, 0xcbf2_9ce4_8422_2325);
    assert_eq!(left_game.save_state(), right_game.save_state());
}
