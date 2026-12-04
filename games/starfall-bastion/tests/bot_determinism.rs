use starfall_bastion::gameplay::bot::QaBot;
use starfall_bastion::gameplay::rules::{GameEventKind, InputFrame, advance};
use starfall_bastion::gameplay::{GameSnapshot, GameState};

const QA_TICKS: usize = 1_800;

#[derive(Debug, PartialEq, Eq)]
struct QaRun {
    final_state: GameSnapshot,
    inputs: Vec<InputFrame>,
    events: Vec<GameEventKind>,
    outgoing_shots: usize,
    incoming_shots: usize,
    absorptions: usize,
    phase_changes: usize,
    beams: usize,
    wave_events: usize,
    beam_requests: usize,
    full_charge_ticks: usize,
    max_aligned_full: usize,
    max_cluster: usize,
    min_cluster_delta: i32,
}

fn run_bot() -> QaRun {
    let mut snapshot = GameSnapshot::default();
    let mut bot = QaBot::default();
    let mut run = QaRun {
        final_state: snapshot,
        inputs: Vec::with_capacity(QA_TICKS),
        events: Vec::new(),
        outgoing_shots: 0,
        incoming_shots: 0,
        absorptions: 0,
        phase_changes: 0,
        beams: 0,
        wave_events: 0,
        beam_requests: 0,
        full_charge_ticks: 0,
        max_aligned_full: 0,
        max_cluster: 0,
        min_cluster_delta: i32::MAX,
    };

    for _ in 0..QA_TICKS {
        let input = bot.next_input(&snapshot);
        run.inputs.push(input);
        run.beam_requests += usize::from(input.beam);
        if snapshot.player.beam_charge == 100 {
            run.full_charge_ticks += 1;
            let x = snapshot.player.interceptor_x_q16 / 256;
            let mut enemy_x = snapshot
                .entities
                .enemies
                .iter()
                .filter(|enemy| enemy.active)
                .map(|enemy| i32::from(enemy.x_q8))
                .collect::<Vec<_>>();
            enemy_x.sort_unstable();
            for start in 0..enemy_x.len() {
                let count = enemy_x[start..]
                    .iter()
                    .take_while(|position| **position - enemy_x[start] <= 308)
                    .count();
                run.max_cluster = run.max_cluster.max(count);
                if count >= 3 {
                    let center = (enemy_x[start] + enemy_x[start + count - 1]) / 2;
                    run.min_cluster_delta = run.min_cluster_delta.min((center - x).abs());
                }
            }
            let aligned = snapshot
                .entities
                .enemies
                .iter()
                .filter(|enemy| enemy.active && (i32::from(enemy.x_q8) - x).abs() <= 154)
                .count();
            run.max_aligned_full = run.max_aligned_full.max(aligned);
        }
        let events = advance(&mut snapshot, input);
        run.outgoing_shots += events
            .iter()
            .filter(|event| event.kind == GameEventKind::ShotFired)
            .count();
        run.absorptions += events
            .iter()
            .filter(|event| event.kind == GameEventKind::MatchingAbsorption)
            .count();
        run.phase_changes += events
            .iter()
            .filter(|event| event.kind == GameEventKind::PhaseChanged)
            .count();
        run.beams += events
            .iter()
            .filter(|event| event.kind == GameEventKind::BeamFired)
            .count();
        run.wave_events += events
            .iter()
            .filter(|event| {
                matches!(
                    event.kind,
                    GameEventKind::WaveStarted
                        | GameEventKind::LeaderEntered
                        | GameEventKind::WaveCleared
                        | GameEventKind::StageCleared
                )
            })
            .count();
        run.events.extend(events.iter().map(|event| event.kind));
        if snapshot.active_enemy_bolt_count() > 0 {
            run.incoming_shots += 1;
        }
    }
    run.final_state = snapshot;
    run
}

#[test]
fn fixed_seed_bot_produces_rich_replayable_gameplay_for_1800_ticks() {
    let first = run_bot();
    let second = run_bot();
    assert_eq!(first, second);
    assert_eq!(first.final_state.tick, QA_TICKS as u32);
    assert_ne!(first.final_state.state, GameState::Title);
    assert!(first.outgoing_shots > 0);
    assert!(first.incoming_shots > 0);
    assert!(first.absorptions > 0);
    assert!(first.phase_changes > 0);
    assert!(
        first.beams > 0,
        "absorptions={}, charge={}, full_ticks={}, aligned={}, cluster={}, delta={}, requests={}, score={}, stage={}, wave={}, enemies={}",
        first.absorptions,
        first.final_state.player.beam_charge,
        first.full_charge_ticks,
        first.max_aligned_full,
        first.max_cluster,
        first.min_cluster_delta,
        first.beam_requests,
        first.final_state.progression.score,
        first.final_state.progression.stage,
        first.final_state.progression.wave,
        first.final_state.active_enemy_count()
    );
    assert!(
        first.wave_events >= 2,
        "waves={}, score={}, stage={}, wave={}, active={:?}, player_x={}, player_v={}, lives={}",
        first.wave_events,
        first.final_state.progression.score,
        first.final_state.progression.stage,
        first.final_state.progression.wave,
        first
            .final_state
            .entities
            .enemies
            .iter()
            .filter(|enemy| enemy.active)
            .map(|enemy| (enemy.kind, enemy.hit_points, enemy.x_q8, enemy.z_q8))
            .collect::<Vec<_>>(),
        first.final_state.player.interceptor_x_q16 / 256,
        first.final_state.player.interceptor_velocity_q16,
        first.final_state.progression.lives
    );
}
