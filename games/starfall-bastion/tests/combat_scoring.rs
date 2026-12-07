use starfall_bastion::gameplay::GameSnapshot;
use starfall_bastion::gameplay::entities::{Enemy, EnemyKind, Projectile};
use starfall_bastion::gameplay::rules::{GameEventKind, InputFrame, advance};

fn kill_points(kind: EnemyKind, diving: bool) -> u32 {
    let mut game = GameSnapshot::new_run(0);
    game.entities.enemies = [Enemy::default(); 56];
    game.entities.enemies[0] = Enemy {
        active: true,
        diving,
        kind,
        hit_points: 1,
        x_q8: 0,
        z_q8: 0,
        action_timer: 120,
        ..Enemy::default()
    };
    game.entities.player_bolts[0] = Projectile {
        active: true,
        x_q8: 0,
        z_q8: -108,
        vz_q8: 108,
        lifetime: 20,
        ..Projectile::default()
    };

    advance(&mut game, InputFrame::default())
        .into_iter()
        .find(|event| event.kind == GameEventKind::EnemyKilled)
        .expect("projectile should kill the enemy")
        .value
}

#[test]
fn diving_formation_enemy_awards_twenty_points() {
    assert_eq!(kill_points(EnemyKind::Prism, true), 20);
}

#[test]
fn formation_and_diving_leader_kills_keep_their_scores() {
    assert_eq!(kill_points(EnemyKind::Prism, false), 10);
    assert_eq!(kill_points(EnemyKind::Leader, true), 100);
}
