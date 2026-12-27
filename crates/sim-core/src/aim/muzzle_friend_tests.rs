//! A friend on the line of fire (ADR 0019 §4, direct-fire amendment): a soldier does not shoot
//! through one he knows of, keeps his aim while the friend passes, takes another man meanwhile if
//! one is clear, and otherwise steps aside to see past him when a short step clears the line.

use super::{safety::*, timing::AimKey, *};
use crate::{
    terrain::TerrainCache,
    test_builders::{hold_soldier, scenario},
    Battle,
};

const SHOOTER: u32 = 1;
const FRIEND: u32 = 2;
const NEAR: u32 = 50;
const FAR: u32 = 51;
const SHOOTER_AT: Point = Point { x: 10.5, y: 12.5 };
/// One metre ahead of the shooter on his line to `NEAR`.
const IN_THE_WAY: Point = Point { x: 11.5, y: 12.5 };
const ASIDE: Point = Point { x: 11.5, y: 14.0 };

fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// Whether the friend, as `definition` at `at`, blocks a standing shooter's shot at a man's chest
/// 40 m east.
fn blocks(definition: &str, faction: u32, at: Point) -> bool {
    friend_in_way(definition, faction, at, pt(50.5, 12.5)).is_some()
}

/// The friend in the way of a standing shooter's shot at a man's chest at `aim`, with the friend
/// as `definition` at `at`.
fn friend_in_way(definition: &str, faction: u32, at: Point, aim: Point) -> Option<FriendInWay> {
    friend_in_way_from(SHOOTER_AT, definition, faction, at, aim)
}

/// `friend_in_way` for a shooter at `from`.
fn friend_in_way_from(
    from: Point,
    definition: &str,
    faction: u32,
    at: Point,
    aim: Point,
) -> Option<FriendInWay> {
    let units = [
        hold_soldier(1, 0, "fr-infantry-1914", from, None),
        hold_soldier(2, faction, definition, at, None),
    ]
    .map(Unit::new);
    let map = ArenaMap::flat(1000, 24);
    let cache = TerrainCache::without_neighbors(&map);
    let mut spatial = SpatialGrid::new(map.width, map.height);
    spatial.rebuild(&units);
    let world = WorldView {
        units: &units,
        spatial: &spatial,
        terrain: cache.view(&map),
        tick: 0,
    };
    way_past_friend(
        &units[0],
        0,
        world,
        units[0].body().muzzle_height(),
        aim,
        1.2,
    )
}

#[test]
fn a_friend_he_knows_of_on_the_line_blocks_the_shot() {
    let man = "fr-infantry-1914";
    assert!(blocks(man, 0, IN_THE_WAY));
    assert!(blocks(man, 0, pt(13.4, 12.6)), "just inside three metres");
    assert!(
        blocks(man, 0, pt(13.6, 12.5)),
        "farther on, within voice range"
    );
    assert!(blocks(man, 0, pt(40.5, 12.6)), "farther on, in sight");
    assert!(!blocks(man, 0, pt(50.9, 12.5)), "past the man aimed at");
    assert!(!blocks(man, 0, pt(11.5, 13.1)), "a step to the side");
    assert!(!blocks(man, 0, pt(9.5, 12.5)), "behind him");
    assert!(!blocks(man, 1, IN_THE_WAY), "an enemy is no friend");
}

/// He steps aside only as far as `MAX_SIDE_STEP_M`: a step at the muzzle moves the line at the
/// friend by its share `1 - s / dist`.
#[test]
fn he_steps_past_a_friend_only_where_a_short_step_clears_the_line() {
    let man = "fr-infantry-1914";
    let aim = pt(50.5, 12.5);
    let step = |x| {
        friend_in_way(man, 0, pt(x, 12.5), aim)
            .expect("in the way")
            .step_to
    };
    // Near him a step of under 0.7 m leaves him room to spare; a quarter of the way to the man it
    // takes a third more. Halfway there is no such room within 1 m, and he steps barely clear.
    let near = step(11.5).expect("a step").distance(SHOOTER_AT);
    let quarter = step(20.5).expect("a step").distance(SHOOTER_AT);
    let halfway = step(30.5).expect("a step").distance(SHOOTER_AT);
    assert!(
        near < 0.7 && (quarter / near - 1.3).abs() < 0.01,
        "{near} {quarter}"
    );
    assert!(halfway < 0.8, "{halfway}");
    assert_eq!(step(40.5), None, "close to the man no step clears it");
}

/// He leaves himself room, or the friend would be in his way again for the next man he picks, and he
/// would step to and fro between the two.
#[test]
fn one_step_past_a_friend_also_clears_the_line_to_a_man_beside_his_target() {
    let (man, friend) = ("fr-infantry-1914", pt(16.5, 12.5));
    let past = friend_in_way(man, 0, friend, pt(110.5, 12.5))
        .and_then(|way| way.step_to)
        .expect("a step");
    for beside in [9.5, 12.5, 15.5] {
        let way = friend_in_way_from(past, man, 0, friend, pt(110.5, beside));
        assert_eq!(way, None, "aiming at y = {beside} from {past:?}");
    }
}

/// A friend beyond voice range and out of his sight stays a risk he takes (ADR 0009).
#[test]
fn a_friend_he_cannot_know_of_does_not_stop_him() {
    let man = "fr-infantry-1914";
    let aim = pt(990.5, 12.5);
    assert!(friend_in_way(man, 0, pt(60.5, 12.5), aim).is_some());
    assert_eq!(friend_in_way(man, 0, pt(900.5, 12.5), aim), None);
}

#[test]
fn a_standing_man_shoots_over_a_friend_lying_in_front_of_him() {
    let prone = |stance| {
        let mut units = [
            hold_soldier(1, 0, "fr-infantry-1914", SHOOTER_AT, None),
            hold_soldier(2, 0, "fr-infantry-1914", IN_THE_WAY, None),
        ]
        .map(Unit::new);
        units[1].def = crate::morale::posture_def(units[1].standing_def, stance);
        let map = ArenaMap::flat(60, 24);
        let cache = TerrainCache::without_neighbors(&map);
        let mut spatial = SpatialGrid::new(map.width, map.height);
        spatial.rebuild(&units);
        let world = WorldView {
            units: &units,
            spatial: &spatial,
            terrain: cache.view(&map),
            tick: 0,
        };
        way_past_friend(
            &units[0],
            0,
            world,
            units[0].body().muzzle_height(),
            pt(50.5, 12.5),
            1.2,
        )
        .is_some()
    };
    assert!(prone(Stance::Standing));
    assert!(!prone(Stance::Prone));
}

/// A French rifleman with a friend at `friend`, and unarmed Germans in the open: `NEAR` 100 m east
/// on his row and, with `second_enemy`, `FAR` 115 m away to one side.
fn battle(friend: Point, second_enemy: bool) -> Battle {
    let man = |id, faction, at, armed: bool| UnitPlacement {
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            fire_posture: Some(FirePosture::Standing),
            fire_tempo: Some(FireTempo::Aimed),
            tempo_latitude: Some(TempoLatitude::Strict),
            engagement_distance: Some(250.0),
            ..Default::default()
        },
        loadout: (!armed).then(|| UnitLoadout::Inline { entries: vec![] }),
        ..hold_soldier(id, faction, "fr-infantry-1914", at, None)
    };
    let mut units = vec![
        man(SHOOTER, 0, SHOOTER_AT, true),
        man(FRIEND, 0, friend, false),
        man(NEAR, 1, pt(110.5, 12.5), false),
    ];
    if second_enemy {
        units.push(man(FAR, 1, pt(115.5, 58.5), false));
    }
    Battle::new(scenario(ArenaMap::flat(160, 60), units)).unwrap()
}

/// Steps with everyone unhurt, calm and where he stands, the friend at `friend`.
fn step(battle: &mut Battle, friend: Point) {
    for u in battle.units_mut_for_test() {
        u.vitals.wounds = None;
        (u.vitals.hp, u.vitals.max_hp) = (10_000.0, 10_000.0);
        if let Some(m) = u.morale.as_mut() {
            (m.morale, m.suppression) = (100.0, 0.0);
        }
        if u.placement.id == FRIEND {
            u.nav.position = friend;
        }
    }
    battle.step();
}

fn shooter(battle: &Battle) -> &Unit {
    &battle.units_for_test()[0]
}

#[test]
fn he_shoots_at_another_man_when_a_friend_blocks_the_nearest() {
    let first_shot = |friend| {
        let mut b = battle(friend, true);
        for _ in 0..400 {
            step(&mut b, friend);
            if let Some((id, _)) = shooter(&b).combat.fire_target {
                return Some(id);
            }
        }
        None
    };
    assert_eq!(first_shot(ASIDE), Some(NEAR));
    assert_eq!(first_shot(IN_THE_WAY), Some(FAR));
}

#[test]
fn he_keeps_his_aim_while_a_friend_passes_and_fires_once_he_is_clear() {
    let mut b = battle(ASIDE, false);
    let aiming = |b: &Battle| shooter(b).combat.aim.current(b.tick()) == Some(AimKey::Unit(NEAR));
    let mut waited = 0;
    while !aiming(&b) {
        step(&mut b, ASIDE);
        waited += 1;
        assert!(waited < 400, "he never aimed at the man");
    }
    // The friend stands there past the moment the shot would have come, wherever he steps.
    while b.tick() <= shooter(&b).combat.aim.ready_tick + 40 {
        b.units_mut_for_test()[0].nav.position = SHOOTER_AT;
        b.units_mut_for_test()[0].nav.side_step = None;
        step(&mut b, IN_THE_WAY);
        assert_eq!(shooter(&b).combat.shots, 0, "he shot at his friend's back");
        assert!(aiming(&b), "he kept his rifle on the man");
    }
    for _ in 0..10 {
        step(&mut b, ASIDE);
    }
    assert_eq!(
        shooter(&b).combat.shots,
        1,
        "he fires as soon as it is clear"
    );
}

#[test]
fn he_steps_aside_to_shoot_past_a_friend_who_stays_in_the_way() {
    // A little to either side of the line, and dead ahead.
    for off in [-0.2, 0.0, 0.2] {
        let friend = pt(IN_THE_WAY.x, IN_THE_WAY.y + off);
        let mut b = battle(friend, false);
        for _ in 0..400 {
            step(&mut b, friend);
        }
        assert!(shooter(&b).combat.shots >= 2, "friend {off} m off the line");
        let moved = shooter(&b).nav.position.distance(SHOOTER_AT);
        assert!(moved > 0.0 && moved < 0.7, "stepped {moved} m");
        let hits = b.impacts_since(0);
        assert!(
            hits.iter().all(|i| i.hit_unit_id != Some(FRIEND)),
            "the friend at {off} m was hit"
        );
    }
}

#[test]
fn he_steps_past_a_friend_standing_farther_along_his_line() {
    // A squad leader's place in skirmish order is 4 m behind his men.
    for ahead in [4.0, 8.0] {
        let friend = pt(SHOOTER_AT.x + ahead, SHOOTER_AT.y);
        let mut b = battle(friend, false);
        for _ in 0..400 {
            step(&mut b, friend);
        }
        assert!(shooter(&b).combat.shots >= 2, "friend {ahead} m ahead");
        let moved = shooter(&b).nav.position.distance(SHOOTER_AT);
        assert!(moved > 0.0 && moved < 0.8, "stepped {moved} m");
        assert!(
            b.impacts_since(0)
                .iter()
                .all(|i| i.hit_unit_id != Some(FRIEND)),
            "the friend {ahead} m ahead was hit"
        );
    }
}

#[test]
fn he_does_not_step_into_a_wall_or_while_nobody_is_in_his_way() {
    let mut b = battle(ASIDE, false);
    for _ in 0..200 {
        step(&mut b, ASIDE);
    }
    assert_eq!(shooter(&b).nav.position, SHOOTER_AT);
    // Asked to step into a walled cell, he stays where he is.
    let mut map = ArenaMap::flat(60, 24);
    map.obstacles.push(Obstacle {
        x: 10,
        y: 13,
        width: 1,
        height: 1,
        height_metres: 1.0,
    });
    let at = pt(10.5, 12.9);
    let mut u = Unit::new(hold_soldier(1, 0, "fr-infantry-1914", at, None));
    u.nav.side_step = Some(pt(10.5, 13.2));
    crate::movement::execute(std::slice::from_mut(&mut u), &map, 1);
    assert_eq!(u.nav.position, at);
}
